//! Time management (roadmap S4 step 3): how long to think about a move,
//! from the clock the GUI sends with `go` (`wtime`, `btime`, `winc`,
//! `binc`, `movestogo`).

use std::time::Duration;

/// The moves the remaining time is spread over when the GUI doesn't say
/// (`movestogo` is only sent with classical time controls).
const DEFAULT_MOVES_TO_GO: u64 = 30;

/// No limit goes below this, in milliseconds, so a nearly empty clock
/// still gives a move at once: the search stops at its first check and
/// answers with what it has.
const MIN_MS: u64 = 1;

/// How long to think about one move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeBudget {
    /// Don't start another depth after this.
    pub soft: Duration,
    /// Stop at once after this.
    pub hard: Duration,
}

/// The time budget for a move, from the side to move's remaining time and
/// increment, the moves left until the next time control (if any), and the
/// `Move Overhead` kept back for the move to reach the GUI. All in
/// milliseconds.
///
/// The remaining time, less the overhead, is shared evenly over the moves
/// to go (30 if not given), plus three quarters of the increment: that is
/// the soft limit. The hard limit is three times that, but never more than
/// a quarter of the remaining time, so one move can't take the whole
/// clock. Neither goes below 1 ms, and the soft limit never passes the
/// hard one.
pub fn time_budget(
    time_ms: u64,
    increment_ms: u64,
    moves_to_go: Option<u64>,
    overhead_ms: u64,
) -> TimeBudget {
    let available = time_ms.saturating_sub(overhead_ms);
    let moves = moves_to_go.unwrap_or(DEFAULT_MOVES_TO_GO).max(1);
    let budget = (available / moves).saturating_add(increment_ms / 4 * 3);
    let hard = budget.saturating_mul(3).min(available / 4).max(MIN_MS);
    let soft = budget.min(hard).max(MIN_MS);
    TimeBudget {
        soft: Duration::from_millis(soft),
        hard: Duration::from_millis(hard),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The budget's soft and hard limits, in milliseconds.
    fn ms(time: u64, inc: u64, moves_to_go: Option<u64>, overhead: u64) -> (u128, u128) {
        let budget = time_budget(time, inc, moves_to_go, overhead);
        (budget.soft.as_millis(), budget.hard.as_millis())
    }

    #[test]
    fn the_time_is_shared_over_the_moves_to_go() {
        // 60 s for 20 moves, 50 ms overhead: 2997 ms a move, 3 times that
        // as the hard limit, but at most a quarter of the clock.
        assert_eq!(ms(60_050, 0, Some(20), 50), (3_000, 9_000));
        assert_eq!(ms(60_050, 0, Some(2), 50), (15_000, 15_000));
    }

    #[test]
    fn without_moves_to_go_it_assumes_30() {
        assert_eq!(ms(90_000, 0, None, 0), (3_000, 9_000));
        // movestogo 0 makes no sense; it counts as 1.
        assert_eq!(ms(4_000, 0, Some(0), 0), (1_000, 1_000));
    }

    #[test]
    fn the_increment_adds_three_quarters() {
        // 60 s + 1 s: 2000 + 750.
        assert_eq!(ms(60_000, 1_000, None, 0), (2_750, 8_250));
        // Little time, a big increment: a quarter of the clock caps both.
        assert_eq!(ms(2_000, 10_000, None, 0), (500, 500));
    }

    #[test]
    fn a_nearly_empty_clock_still_gives_a_little_time() {
        assert_eq!(ms(10, 0, None, 0), (1, 1));
        assert_eq!(ms(0, 0, None, 0), (1, 1));
        // An overhead larger than the time left.
        assert_eq!(ms(40, 0, None, 50), (1, 1));
        assert_eq!(ms(40, 5_000, None, 50), (1, 1));
    }

    #[test]
    fn huge_values_do_not_overflow() {
        let budget = time_budget(u64::MAX, u64::MAX, None, 0);
        assert!(budget.soft <= budget.hard);
    }
}
