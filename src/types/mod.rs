//! Basic vocabulary types shared by every other module (D5): squares,
//! bitboards, pieces and moves, plus the board geometry and the attack
//! tables built from them.
//!
//! Nothing here knows about a whole position; that is the job of
//! [`position`](crate::position).

pub mod attacks;
mod bitboard;
mod chess_move;
pub mod geometry;
mod magics;
mod piece;
// PEXT slider attacks (roadmap M9.2): only with the `pext` feature, and only
// when the whole build targets BMI2, since `pext` on a CPU without it is
// undefined behaviour.
#[cfg(all(feature = "pext", target_arch = "x86_64", target_feature = "bmi2"))]
mod pext;
pub mod sliders;
mod square;

pub use bitboard::Bitboard;
pub use chess_move::{Move, MoveFlags};
pub use piece::{PieceType, Side};
pub use square::Square;

#[cfg(all(
    feature = "pext",
    not(all(target_arch = "x86_64", target_feature = "bmi2"))
))]
compile_error!(
    "the `pext` feature needs BMI2 enabled at compile time: build with \
     RUSTFLAGS=\"-C target-feature=+bmi2,+popcnt\" (or \"-C target-cpu=native\" on a \
     CPU that has BMI2), on x86-64. See docs/USER_GUIDE.md, \"Building with PEXT\"."
);
