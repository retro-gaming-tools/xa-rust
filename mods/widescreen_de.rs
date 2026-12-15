//! Widescreen, the German `XA_3DFX.EXE` R 1.1.0 from the 3dfx patch
//! `xa_r110`: as `widescreen_1_1.rs` does for the English 1.1.
//!
//! `0x60d1a60` sets the view, byte for byte English 1.1's `0x20d1a60` but for
//! its addresses (read 2026-12-12): `eax` width, `ebx` height, `ecx` bytes per
//! row, `edx` the buffer, `esi` 0, `edi` the focal length.
//!
//! Screen positions (plan step 4): the projection `0x60d2109` and the
//! visibility test `0x60d6b9d` are 1.1's too (`widescreen_1_1.rs`), at the
//! same addresses but for the 6; the view's right edge is at `0x6175378`.
//!
//! Limits (plan step 5): `0x60d6538` flushes the polygon queue, as 1.1's
//! `0x20d6538`; its lists are elsewhere (`draw_lists::LISTS_GERMAN`).

use crate::code::*;
use recomp_runtime::host::{aspect, draw_lists};
use recomp_runtime::Cpu;

pub fn f_060d6538(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_GERMAN);
    o_060d6538(cpu);
}

/// Draws object list 1 (1.23 `0x10d35f1`), and `..34` list 2.
pub fn f_060d3521(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_GERMAN);
    o_060d3521(cpu);
}

pub fn f_060d3534(cpu: &mut Cpu) {
    draw_lists::note(cpu, &draw_lists::LISTS_GERMAN);
    o_060d3534(cpu);
}

pub fn f_060d1a60(cpu: &mut Cpu) {
    let canvas = cpu.host.glide.as_ref().map_or(640, |glide| glide.canvas);
    let width = aspect::view_width((cpu.eax, cpu.ebx), cpu.host.glide.is_some(), canvas);
    println!("widescreen: view {}x{} from {:#x}, given {width}", cpu.eax, cpu.ebx, cpu.r32(cpu.esp));
    cpu.eax = width;
    o_060d1a60(cpu);
}

pub fn f_060d2109(cpu: &mut Cpu) {
    let out = cpu.edi;
    o_060d2109(cpu);
    if cpu.eax != 0 {
        aspect::to_game_columns(cpu, &aspect::VIEW_GERMAN, out);
    }
}

pub fn f_060d6b9d(cpu: &mut Cpu) {
    if !aspect::in_game_columns(cpu.eax) {
        cpu.eax = 0;
        cpu.returned_to = cpu.pop();
        return;
    }
    o_060d6b9d(cpu);
}
