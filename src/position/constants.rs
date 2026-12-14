//! Sizes used by the position's tables.

/// Number of different castling-rights combinations: four rights, each on
/// or off, gives 2⁴ = 16. One Zobrist key exists for each.
pub const CASTLING_CONFIGURATIONS_NUM: usize = 16;
