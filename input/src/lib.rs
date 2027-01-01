//! Joysticks for a recompiled game, in one copy for every runtime (user,
//! 2026-12-12: a *Controls* tab in the launcher with flight sticks, throttles
//! and rudders; `docs/controller-bindings-plan.md`).
//!
//! - `devices`: the joysticks SDL knows, opened and followed by its events, and
//!   the gamepad as one device more (`Joysticks::gamepad`), which each runtime's
//!   `gamepad.rs` opens. Several gamepads count as one.
//! - `bindings`: a port's table of functions, what each is on by default for
//!   the joysticks connected, and what the player chose instead.
//! - `capture`: the wait for "move an axis or press a button" in the launcher.
//! - `calibrate`: how far each axis really goes and whether its sensor jumps,
//!   measured when the player asks for it, and kept for each model.
//!
//! What a function does in the game is the runtime's. Nothing here draws, and
//! SDL is reached through the runtime's symbol loader, so the crate needs
//! nothing but the standard library and its tests need no hardware.

pub mod bindings;
pub mod calibrate;
pub mod capture;
pub mod devices;

pub use bindings::{axis_name, Bindings, Choice, Function, Preset, Role};
pub use calibrate::{Measure, Ranges, Stage};
pub use capture::Capture;
pub use devices::{Change, Control, Description, Device, Direction, Input, Joysticks, Kind};
