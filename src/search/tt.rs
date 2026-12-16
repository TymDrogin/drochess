//! The transposition table (D31): a memory of positions already searched.
//!
//! The same position is often reached by different move orders (a
//! "transposition": 1. e4 e5 2. Nf3 and 1. Nf3 e5 2. e4 lead to the same
//! board), in the next round of iterative deepening, or on the next move of
//! the game. Instead of searching it again, the search looks it up here.
//!
//! The table is a fixed-size array of [`Entry`] slots. A position's Zobrist
//! key picks its slot, so looking it up is one array access, however full
//! the table is. Many positions share each slot; the slot keeps the newest
//! one ("always replace", D31), and the full key stored in it tells whether
//! it holds the position asked for or another one.

use crate::eval::Score;
use crate::types::Move;

/// Bytes in one megabyte, for the `Hash` option's size.
const BYTES_PER_MEGABYTE: usize = 1024 * 1024;

/// What a stored score means. A search with alpha-beta often stops early
/// and only learns that a position is "at least" or "at most" some score;
/// the table must remember which, or it would treat a guess as a fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// The score is the position's exact value at the stored depth.
    Exact,
    /// The position is worth *at least* the score: a move reached `beta`
    /// and the other moves were skipped (a cutoff), so the real value
    /// may be higher.
    Lower,
    /// The position is worth *at most* the score: no move reached `alpha`,
    /// so every move was only shown to be "no better than" it.
    Upper,
}

/// One slot of the table: what the search learned about one position.
/// 16 bytes, so a megabyte holds 65,536 of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The position's full Zobrist key. The slot is chosen from the key, so
    /// many positions share a slot; comparing the whole key tells them apart.
    pub key: u64,
    /// The best move found, searched first the next time the position comes
    /// up. `None` when no move beat `alpha` ([`Bound::Upper`]), since then
    /// the search can't say which move was best.
    pub best_move: Option<Move>,
    /// The score found, for the side to move. Mate scores are stored
    /// counted from this position, not from the root: see [`score_to_table`].
    pub score: i16,
    /// How many half-moves deep the position was searched. A result is
    /// only trusted for a search at most this deep.
    pub depth: u8,
    /// Whether `score` is exact, a lower bound or an upper bound.
    pub bound: Bound,
}

impl Entry {
    /// An empty slot. Every stored entry has a depth of at least 1, since
    /// the search doesn't store its leaves (depth 0), so depth 0 marks a
    /// slot that holds nothing. (A key of 0 couldn't: a real position may
    /// have it, however unlikely.)
    const EMPTY: Entry = Entry {
        key: 0,
        best_move: None,
        score: 0,
        depth: 0,
        bound: Bound::Exact,
    };
}

/// The transposition table: a fixed number of [`Entry`] slots, chosen by
/// the size given in megabytes (the `Hash` option).
pub struct TranspositionTable {
    slots: Vec<Entry>,
}

impl TranspositionTable {
    /// A table of `megabytes` MB, all slots empty, or `None` for 0, since
    /// `Hash` 0 means no table at all.
    pub fn new(megabytes: usize) -> Option<Self> {
        if megabytes == 0 {
            return None;
        }
        let len = megabytes * BYTES_PER_MEGABYTE / std::mem::size_of::<Entry>();
        Some(Self {
            slots: vec![Entry::EMPTY; len],
        })
    }

    /// The slot for `key`. Multiplying the key by the number of slots and
    /// keeping the top 64 bits of the 128-bit product maps the keys evenly
    /// onto `0..len` for any length, not only a power of two (Lemire's
    /// "multiply-shift" reduction; faster than `key % len`).
    fn index(&self, key: u64) -> usize {
        ((u128::from(key) * self.slots.len() as u128) >> 64) as usize
    }

    /// What the table knows about the position with this `key`, or `None`
    /// when its slot is empty or holds another position.
    pub fn probe(&self, key: u64) -> Option<Entry> {
        let entry = self.slots[self.index(key)];
        (entry.depth > 0 && entry.key == key).then_some(entry)
    }

    /// Stores `entry` in its slot, replacing whatever was there ("always
    /// replace", D31): the newest result is usually the most useful one.
    pub fn store(&mut self, entry: Entry) {
        debug_assert!(entry.depth > 0, "depth 0 marks an empty slot");
        let index = self.index(entry.key);
        self.slots[index] = entry;
    }

    /// Empties every slot, as at the start of a new game.
    pub fn clear(&mut self) {
        self.slots.fill(Entry::EMPTY);
    }

    /// The number of slots.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the table has no slots (never true: a table has at least 1 MB).
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

/// Scores at least this far from zero are mate scores (see
/// [`crate::search::MATE`]).
const MATE_BOUND: Score = super::MATE - super::MAX_MATE_PLY;

/// A score as the table stores it. The search scores a mate by its distance
/// from the root (`MATE - plies from the root`), but the same position can
/// be reached at another distance from the root: in another line, or on
/// the next move of the game. So a mate score is stored counted from this
/// position instead: `ply`, this position's distance from the root, is
/// added to a winning mate and subtracted from a losing one. Other scores
/// are stored as they are. Every score fits in an `i16` (mates are at most
/// 32,000).
pub fn score_to_table(score: Score, ply: Score) -> i16 {
    let relative = if score >= MATE_BOUND {
        score + ply
    } else if score <= -MATE_BOUND {
        score - ply
    } else {
        score
    };
    relative as i16
}

/// The reverse of [`score_to_table`]: a stored score as the search counts
/// it, at a position `ply` half-moves from the root.
pub fn score_from_table(stored: i16, ply: Score) -> Score {
    let score = Score::from(stored);
    if score >= MATE_BOUND {
        score - ply
    } else if score <= -MATE_BOUND {
        score + ply
    } else {
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::MATE;
    use crate::types::{MoveFlags, Square};

    fn entry(key: u64, depth: u8) -> Entry {
        Entry {
            key,
            best_move: Some(Move::encode(
                Square::new(12), // e2
                Square::new(28), // e4
                MoveFlags::DoublePawnPush,
            )),
            score: 35,
            depth,
            bound: Bound::Lower,
        }
    }

    #[test]
    fn an_entry_is_sixteen_bytes() {
        assert_eq!(std::mem::size_of::<Entry>(), 16);
    }

    #[test]
    fn size_is_in_megabytes() {
        assert_eq!(TranspositionTable::new(1).unwrap().len(), 65_536);
        assert_eq!(TranspositionTable::new(3).unwrap().len(), 3 * 65_536);
    }

    #[test]
    fn hash_zero_means_no_table() {
        assert!(TranspositionTable::new(0).is_none());
    }

    #[test]
    fn stores_and_finds_an_entry() {
        let mut table = TranspositionTable::new(1).unwrap();
        let key = 0x1234_5678_9abc_def0;
        assert_eq!(table.probe(key), None);
        table.store(entry(key, 3));
        assert_eq!(table.probe(key), Some(entry(key, 3)));
    }

    #[test]
    fn another_position_in_the_same_slot_is_not_found() {
        let mut table = TranspositionTable::new(1).unwrap();
        // The slot comes from the key's top bits, so these two share one.
        let key = 0xabcd_0000_0000_0001;
        let other = 0xabcd_0000_0000_0002;
        assert_eq!(table.index(key), table.index(other));
        table.store(entry(key, 3));
        assert_eq!(table.probe(other), None);
        // Always replace: the newer position takes the slot.
        table.store(entry(other, 1));
        assert_eq!(table.probe(key), None);
        assert_eq!(table.probe(other), Some(entry(other, 1)));
    }

    #[test]
    fn a_position_with_key_zero_can_be_stored() {
        let mut table = TranspositionTable::new(1).unwrap();
        assert_eq!(table.probe(0), None);
        table.store(entry(0, 2));
        assert_eq!(table.probe(0), Some(entry(0, 2)));
    }

    #[test]
    fn every_slot_is_reachable() {
        let table = TranspositionTable::new(1).unwrap();
        assert_eq!(table.index(0), 0);
        assert_eq!(table.index(u64::MAX), table.len() - 1);
    }

    #[test]
    fn clear_empties_the_table() {
        let mut table = TranspositionTable::new(1).unwrap();
        table.store(entry(42, 3));
        table.clear();
        assert_eq!(table.probe(42), None);
    }

    #[test]
    fn mate_scores_are_stored_from_the_position() {
        // Mating in 3 half-moves from the root, found at ply 2: from the
        // position itself the mate is 1 half-move away.
        assert_eq!(score_to_table(MATE - 3, 2), (MATE - 1) as i16);
        // The same position reached at ply 4 mates 5 half-moves from the root.
        assert_eq!(score_from_table((MATE - 1) as i16, 4), MATE - 5);
        // Being mated works the same way, with the signs flipped.
        assert_eq!(score_to_table(-(MATE - 4), 3), -(MATE - 1) as i16);
        assert_eq!(score_from_table(-(MATE - 1) as i16, 1), -(MATE - 2));
        // Ordinary scores are stored as they are.
        assert_eq!(score_to_table(-250, 7), -250);
        assert_eq!(score_from_table(-250, 7), -250);
    }

    #[test]
    fn scores_round_trip_at_any_ply() {
        for score in [0, 1, -1, 900, -900, MATE - 1, MATE - 40, -MATE, -(MATE - 9)] {
            for ply in 0..20 {
                assert_eq!(score_from_table(score_to_table(score, ply), ply), score);
            }
        }
    }
}
