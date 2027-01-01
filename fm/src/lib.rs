//! FM music, as a sound card of the 1990s made it.
//!
//! - `opl3`: the chip (Yamaha's YMF262, which also acts as the older OPL2).
//! - `output`: the chip's samples at the mixer's 44,100 a second.
//! - `miles`: the Miles Sound System's FM drivers and instrument files.
//!
//! A game with another sound library brings its own driver and uses the first two.

pub mod miles;
pub mod opl3;
pub mod output;
