//! Widescreen, `XA_3DFX.EXE` E 1.1.0 from the English CD: as `widescreen.rs`
//! does for 1.23.
//!
//! `0x20d1a60` sets the view here, with other registers than 1.23's: `eax`
//! its width, `ebx` its height, `ecx` the bytes per row, `edx` the buffer,
//! `esi` 0, `edi` the focal length. No origin.
//!
//! Screen positions (plan step 4): `0x20d2109` projects one point to two
//! `int32`s at `edi` and returns 1 (0 behind the near plane), for the sight,
//! target rings and lead marker; `0x20d6b9d` tells whether the point at `eax`,
//! `ebx` with depth `ecx` is seen, for whether those get drawn.
//!
//! Limits (plan step 5): `0x20d6538` flushes the polygon queue, as 1.23's
//! `0x10d6588`.

use crate::code::*;
use recomp_runtime::host::{aspect, draw_lists};
use recomp_runtime::Cpu;

pub fn f_020d6538(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_1_1);
    o_020d6538(cpu);
}

/// Draws object list 1 (1.23 `0x10d35f1`), and `..34` list 2.
pub fn f_020d3521(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_1_1);
    o_020d3521(cpu);
}

pub fn f_020d3534(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_1_1);
    o_020d3534(cpu);
}

pub fn f_020d1a60(cpu: &mut Cpu) {
    let canvas = cpu.host.glide.as_ref().map_or(640, |glide| glide.canvas);
    let width = aspect::view_width((cpu.eax, cpu.ebx), cpu.host.glide.is_some(), canvas);
    println!("widescreen: view {}x{} from {:#x}, given {width}", cpu.eax, cpu.ebx, cpu.r32(cpu.esp));
    cpu.eax = width;
    o_020d1a60(cpu);
}

pub fn f_020d2109(cpu: &mut Cpu) {
    let out = cpu.edi;
    o_020d2109(cpu);
    if cpu.eax != 0 {
        aspect::to_game_columns(cpu, &aspect::VIEW_1_1, out);
    }
}

pub fn f_020d6b9d(cpu: &mut Cpu) {
    if !aspect::in_game_columns(cpu.eax) {
        cpu.eax = 0;
        cpu.returned_to = cpu.pop();
        return;
    }
    o_020d6b9d(cpu);
}
