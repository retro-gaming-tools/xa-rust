//! Widescreen, `XA_3DFX.EXE` 1.23: the engine's view gets the canvas's width
//! (`host::aspect`, the shape of the launcher's *3D resolution*), so it draws more of the
//! world at the sides, with the same height and focal length: nothing is
//! stretched. At 4:3, and without Glide, it gets 640 as before.
//!
//! `0x10d1a70` sets the view: `eax`, `ebx` its origin, `ecx` its width, `edx`
//! its height, `esi` the focal length, `edi` the bytes per row, and the buffer
//! on the stack. The engine's culling, clipping and projection all read the
//! block it fills (`docs/widescreen.md` in the port's repo, sections 1 and 2).
//!
//! 1.1 and the German program have their own files, `widescreen_1_1.rs` and
//! `widescreen_de.rs`: each calls its own program's original.
//!
//! Screen positions (plan step 4): `0x10d21c9` projects one point to two
//! `int32`s at `edi` and returns 1 (0 behind the near plane), for the sight,
//! target rings and lead marker, which are the game's 2D, 640 columns in the
//! middle of the wide view: x is moved into them (`aspect::to_game_columns`).
//! `0x10d6bb9` tells whether the point at `eax`, `ebx` with depth `ecx` is
//! seen, for whether those get drawn: not in the side strips, where the 2D has
//! no columns.
//!
//! Limits (plan step 5): `draw_lists::note` logs how full the engine's lists
//! get, read where each is fullest: `0x10d3604` draws (and empties) object
//! list 2, `0x10d35f1` object list 1, and `0x10d6588` flushes the polygon
//! queue to Glide, in that order each frame.

use crate::code::*;
use recomp_runtime::host::{aspect, draw_lists};
use recomp_runtime::Cpu;

pub fn f_010d6588(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_1_23);
    o_010d6588(cpu);
}

pub fn f_010d35f1(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_1_23);
    o_010d35f1(cpu);
}

pub fn f_010d3604(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_1_23);
    o_010d3604(cpu);
}

pub fn f_010d1a70(cpu: &mut Cpu) {
    let canvas = cpu.host.glide.as_ref().map_or(640, |glide| glide.canvas);
    let width = aspect::view_width((cpu.ecx, cpu.edx), cpu.host.glide.is_some(), canvas);
    println!("widescreen: view {}x{} from {:#x}, given {width}", cpu.ecx, cpu.edx, cpu.r32(cpu.esp));
    cpu.ecx = width;
    o_010d1a70(cpu);
}

pub fn f_010d21c9(cpu: &mut Cpu) {
    let out = cpu.edi;
    o_010d21c9(cpu);
    if cpu.eax != 0 {
        aspect::to_game_columns(cpu, &aspect::VIEW_1_23, out);
    }
}

/// Returns 0 itself for a point outside the 640 columns, as the original's
/// own tests do: `ret`, the caller checks `returned_to`.
pub fn f_010d6bb9(cpu: &mut Cpu) {
    if !aspect::in_game_columns(cpu.eax) {
        cpu.eax = 0;
        cpu.returned_to = cpu.pop();
        return;
    }
    o_010d6bb9(cpu);
}
