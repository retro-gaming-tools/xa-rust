//! The picture's shape: 4:3 as the game was made, or wider (user, 2026-12-12:
//! "glide first, default 4:3, cap at 21:9"). Wider shows more of the world at
//! the sides, nothing stretched: the game's 3D is drawn on a canvas
//! `canvas_width()` by 480, and its 640x480 2D (HUD, menus, text) in the
//! middle of it, `margin()` from the left. Plan and findings: the port's
//! `docs/widescreen.md`.
//!
//! Standard library only, and nothing of the game, so that it can move into
//! the shared host crate (`tools/recomp/host`) when a second port takes it.
//!
//! The choice comes from `RECOMP_ASPECT` (the loader sets it from the
//! launcher's *3D resolution* row or `--aspect=`), and is settled once, when
//! the window opens: `auto` takes the display's shape then.
//!
//! The launcher has one row for both (user, 2026-12-14: "just make one row,
//! with the displays resolution as default"): `choices` lists the display's
//! own size first, then every standard size of every shape; picking one
//! sets the shape and the height together.

use std::sync::OnceLock;

/// The choices, as the launcher shows them and `--aspect=` and `settings.ini`
/// name them.
pub const NAMES: [&str; 5] = ["4:3", "16:10", "16:9", "21:9", "Auto"];
/// The choice when none is given or saved: `Auto`, the display's own shape
/// (user, 2026-12-12: "the aspect ratio should be initially on auto"; it was
/// 4:3 until then). Without a display, as in headless runs, that is 4:3.
pub const DEFAULT: usize = 4;

/// The game's own width and height, in its pixels.
const GAME: (usize, usize) = (640, 480);
/// The widest picture: 3440x1440's shape, 43:18 (about 97 degrees across
/// here). The user capped it at 21:9 on 2026-12-12, since a view much wider
/// (32:9) looks like a fisheye; on 2026-12-14 at the "21:9" displays' real
/// shapes, so that 3440x1440 is drawn exactly ("shouldn't we have 3440 x 1440
/// as 21:9 resolution?"). A wider display gets bars at the sides.
const WIDEST: f64 = 43.0 / 18.0;
/// The sizes of the "21:9" displays, which aren't quite 21:9 nor one shape:
/// 2560x1080 and 5120x2160 are 64:27, 3440x1440 is 43:18.
const SIZES_21_9: [(usize, usize); 3] = [(2560, 1080), (3440, 1440), (5120, 2160)];

/// The index into `NAMES` of a name, ignoring case; None for anything else.
pub fn index_of(name: &str) -> Option<usize> {
    NAMES.iter().position(|known| known.eq_ignore_ascii_case(name.trim()))
}

/// The picture's shape, width over height, for a choice and, for `Auto`, the
/// display's size: from 4:3 (also for anything narrower) to 43:18. For
/// "21:9" that of 2560x1080; `shape_at` has each of its sizes' own.
pub fn shape_for(index: usize, display: Option<(i32, i32)>) -> f64 {
    let shape = match NAMES.get(index).copied() {
        Some("16:10") => 16.0 / 10.0,
        Some("16:9") => 16.0 / 9.0,
        Some("21:9") => 64.0 / 27.0,
        Some("Auto") => match display {
            Some((width, height)) if width > 0 && height > 0 => width as f64 / height as f64,
            _ => 4.0 / 3.0,
        },
        _ => 4.0 / 3.0,
    };
    shape.clamp(4.0 / 3.0, WIDEST)
}

/// The shape of a choice drawn at this height: `shape_for`, but for "21:9"
/// the shape of its size at that height (3440x1440's is wider than the others).
pub fn shape_at(index: usize, height: usize, display: Option<(i32, i32)>) -> f64 {
    match SIZES_21_9.iter().find(|size| size.1 == height) {
        Some(&(width, height)) if NAMES.get(index) == Some(&"21:9") => width as f64 / height as f64,
        _ => shape_for(index, display),
    }
}

/// A width for a height in this shape, rounded to an even number.
fn even_width(height: usize, shape: f64) -> usize {
    (height as f64 * shape / 2.0).round() as usize * 2
}

/// The width of the canvas, in game pixels, for a shape: 480 times it,
/// rounded to an even number, from 640 (4:3) to 1146 (3440x1440's).
pub fn canvas_width_of(shape: f64) -> usize {
    even_width(GAME.1, shape)
}

/// The width of the canvas for a choice at its first height, for tests.
#[cfg(test)]
fn width_for(index: usize, display: Option<(i32, i32)>) -> usize {
    canvas_width_of(shape_for(index, display))
}

/// The heights the *3D resolution* row offers at each shape, so that each is
/// a standard size (user, 2026-12-12: "the standard 720p, 1080p, 1440 etc.";
/// 2026-12-13: 4:3 needs 1024x768, the Steam Deck is 1280x800). The width
/// follows from the shape (`pixel_width`).
/// 4:3: 640x480, 800x600, 1024x768, 1280x960, 1600x1200, 1920x1440 (the 3x of
/// earlier versions), 2048x1536, 2880x2160, 3840x2880.
const HEIGHTS_4_3: [usize; 9] = [480, 600, 768, 960, 1200, 1440, 1536, 2160, 2880];
/// 16:10: 1280x800 (the Steam Deck), 1440x900, 1680x1050, 1920x1200, 2560x1600.
const HEIGHTS_16_10: [usize; 5] = [800, 900, 1050, 1200, 1600];
/// 16:9: 1280x720, 1366x768, 1600x900, 1920x1080, 2560x1440, 3840x2160.
const HEIGHTS_16_9: [usize; 6] = [720, 768, 900, 1080, 1440, 2160];
/// "21:9": the displays' own sizes, `SIZES_21_9`.
const HEIGHTS_21_9: [usize; 3] = [SIZES_21_9[0].1, SIZES_21_9[1].1, SIZES_21_9[2].1];
/// The lowest and highest height drawn: the game's own and 6 times it.
pub const LOWEST: usize = 480;
pub const HIGHEST: usize = 2880;
/// A height setting that means the display's own (user, 2026-12-13: a fresh
/// start on the Steam Deck should get its 800, not 1440). What a fresh
/// start has, and what is saved until the player picks one.
pub const DISPLAY_HEIGHT: usize = 0;
/// The height for `DISPLAY_HEIGHT` when no display is known (headless runs):
/// 1920x1440 at 4:3, as the 3x of earlier versions.
pub const DEFAULT_HEIGHT: usize = 1440;

/// The display's size, once the launcher or the game window asked SDL for it.
static DISPLAY: OnceLock<(i32, i32)> = OnceLock::new();

/// Notes the display's size (the first one given counts).
pub fn set_display(display: Option<(i32, i32)>) {
    if let Some((width, height)) = display.filter(|(width, height)| *width > 0 && *height > 0) {
        let _ = DISPLAY.set((width, height));
    }
}

/// The display's size, if the launcher or the game window has been opened.
pub fn display() -> Option<(i32, i32)> {
    DISPLAY.get().copied()
}

/// `Auto`'s place in `NAMES`.
pub const AUTO: usize = 4;

/// The display's own height, as drawn: from the lowest to the highest, or
/// `DEFAULT_HEIGHT` when no display is known.
fn display_height(display: Option<(i32, i32)>) -> usize {
    display.map_or(DEFAULT_HEIGHT, |(_, height)| (height.max(0) as usize).clamp(LOWEST, HIGHEST))
}

/// The standard heights of a shape, lowest first; for `Auto` only the
/// display's own.
pub fn heights_for(index: usize, display: Option<(i32, i32)>) -> Vec<usize> {
    match NAMES.get(index).copied() {
        Some("16:10") => HEIGHTS_16_10.to_vec(),
        Some("16:9") => HEIGHTS_16_9.to_vec(),
        Some("21:9") => HEIGHTS_21_9.to_vec(),
        Some("Auto") => vec![display_height(display)],
        _ => HEIGHTS_4_3.to_vec(),
    }
}

/// The height drawn for a setting: `Auto` always the display's own (user,
/// 2026-12-14), any other shape the one of its standard heights nearest the
/// one asked for (`DISPLAY_HEIGHT` asks for the display's).
pub fn fit_height(index: usize, display: Option<(i32, i32)>, wanted: usize) -> usize {
    let wanted = if wanted == DISPLAY_HEIGHT { display_height(display) } else { wanted };
    *heights_for(index, display).iter().min_by_key(|&&height| height.abs_diff(wanted)).unwrap()
}

/// What the *3D resolution* row offers, as (shape, height) pairs: first the
/// display's own size (`Auto`, `DISPLAY_HEIGHT`), the default, then every
/// standard size of every shape, by width and then height. The display's own
/// size is among them too when it's a standard one (user, 2026-12-14: "although
/// it's the display's resolution, add it to [the] normal option[s]").
pub fn choices(display: Option<(i32, i32)>) -> Vec<(usize, usize)> {
    let mut sizes: Vec<(usize, usize)> = (0..AUTO)
        .flat_map(|index| heights_for(index, display).into_iter().map(move |height| (index, height)))
        .collect();
    sizes.sort_by_key(|&(index, height)| (size_for(index, display, height), index));
    sizes.insert(0, (AUTO, DISPLAY_HEIGHT));
    sizes
}

/// The place in `choices` of a setting: the display's own for `Auto`, else
/// the entry of its shape at the height drawn.
pub fn choice_of(index: usize, display: Option<(i32, i32)>, wanted: usize) -> usize {
    if index == AUTO {
        return 0;
    }
    let drawn = fit_height(index, display, wanted);
    choices(display).iter().position(|&(shape, height)| shape == index && height == drawn).unwrap_or(0)
}

/// The *3D resolution* row's next choice, `step` along `choices` from the
/// setting now (0, a click or Enter, is one on), round from the end to the
/// start: the new shape and height.
pub fn next_choice(index: usize, display: Option<(i32, i32)>, wanted: usize, step: i32) -> (usize, usize) {
    let all = choices(display);
    let at = choice_of(index, display, wanted) as i32 + if step == 0 { 1 } else { step };
    all[at.rem_euclid(all.len() as i32) as usize]
}

/// The size drawn, width and height, for a choice and a height setting.
pub fn size_for(index: usize, display: Option<(i32, i32)>, wanted: usize) -> (usize, usize) {
    let height = fit_height(index, display, wanted);
    (pixel_width(height, shape_at(index, height, display)), height)
}

/// The picture's width in its own pixels at this height and shape: 2560 for
/// 1440 at 16:9, where the canvas's 854 game pixels three times over would be 2562.
pub fn pixel_width(height: usize, shape: f64) -> usize {
    even_width(height, shape)
}

/// The choice this run was started with.
pub fn chosen() -> usize {
    std::env::var("RECOMP_ASPECT").ok().and_then(|name| index_of(&name)).unwrap_or(0)
}

/// The canvas's width in game pixels and its shape.
static CANVAS: OnceLock<(usize, f64)> = OnceLock::new();

/// The height asked for this run: `RECOMP_HEIGHT` (the loader sets it), or
/// the earlier `RECOMP_SCALE` 480 times over, or the display's own.
pub fn chosen_height() -> usize {
    let env = |name: &str| std::env::var(name).ok().and_then(|value| value.parse::<usize>().ok());
    env("RECOMP_HEIGHT").or(env("RECOMP_SCALE").map(|scale| scale * GAME.1)).unwrap_or(DISPLAY_HEIGHT)
}

/// Settles the canvas once, with the display's size for `Auto` (none when
/// there's no window, as in headless runs: 4:3 then) and, for "21:9", the
/// shape of the height drawn. Later calls change nothing. Returns the width.
pub fn settle(display: Option<(i32, i32)>) -> usize {
    set_display(display);
    CANVAS.get_or_init(|| {
        let display = display.or(self::display());
        let shape = shape_at(chosen(), fit_height(chosen(), display, chosen_height()), display);
        (canvas_width_of(shape), shape)
    }).0
}

/// The canvas's width in game pixels: 640 for 4:3.
pub fn canvas_width() -> usize {
    settle(None)
}

/// The canvas's shape, width over height: exactly 16/9 for 16:9, which its
/// width in game pixels (854) only comes near.
pub fn canvas_shape() -> f64 {
    settle(None);
    CANVAS.get().map_or(4.0 / 3.0, |canvas| canvas.1)
}

/// Where the game's 640 columns start on the canvas.
pub fn margin() -> usize {
    (canvas_width() - GAME.0) / 2
}

/// The width a game's 3D view gets, for a mod on the function that sets the
/// view (plan step 3): the canvas's, when the game asks for the whole 640x480
/// screen and draws through Glide (`glide_open`), which is what draws wider;
/// otherwise what it asked for. The height and the focal length stay, so the
/// view shows more at the sides (Hor+), nothing stretched.
pub fn view_width(asked: (u32, u32), glide_open: bool, canvas: usize) -> u32 {
    if glide_open && asked == (GAME.0 as u32, GAME.1 as u32) { canvas as u32 } else { asked.0 }
}

/// The margin of a canvas this wide, for code that has the width at hand
/// (and for tests, which can't settle the canvas twice).
pub fn margin_of(width: usize) -> usize {
    width.saturating_sub(GAME.0) / 2
}

/// The engine's view block, which its set view fills (`docs/formats.md`,
/// "The view block"): the one field the screen-position mods read (plan
/// step 4). One per program; the field's place differs.
pub struct ViewBlock {
    /// The view's right edge: its width less one, an `int32`.
    pub right_edge: u32,
}

/// `XA_3DFX.EXE` 1.23.
pub const VIEW_1_23: ViewBlock = ViewBlock { right_edge: 0x117554c };
/// `XA_3DFX.EXE` E 1.1.0 from the English CD.
pub const VIEW_1_1: ViewBlock = ViewBlock { right_edge: 0x2175458 };
/// The German CD's `XA_3DFX.EXE` (1.1's code, its data 0xe0 lower).
pub const VIEW_GERMAN: ViewBlock = ViewBlock { right_edge: 0x6175378 };

impl ViewBlock {
    /// The view's width in game pixels.
    pub fn width(&self, cpu: &crate::cpu::Cpu) -> i32 {
        cpu.r32(self.right_edge) as i32 + 1
    }
}

/// How far a view this wide reaches past the game's 640 columns on each
/// side: 0 for the game's own views, 107 for a 16:9 view of 854.
pub fn side_reach(width: i32) -> i32 {
    if width > GAME.0 as i32 { (width - GAME.0 as i32) / 2 } else { 0 }
}

/// The last reach logged by `to_game_columns`, so the log says it once.
static LOGGED_REACH: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// After the engine projected a point to screen coordinates at `out` (x,
/// then y, `int32`s) in a widened view: x into the game's 640 columns, where
/// its sight, target rings and lead marker are (plan step 4). The engine
/// counts x from the wide view's left edge; the game's 2D starts `reach`
/// further right.
pub fn to_game_columns(cpu: &mut crate::cpu::Cpu, view: &ViewBlock, out: u32) {
    let reach = side_reach(view.width(cpu));
    if LOGGED_REACH.swap(reach, std::sync::atomic::Ordering::Relaxed) != reach {
        println!("widescreen: screen positions moved {reach} game pixels left, into the 640 columns");
    }
    if reach != 0 {
        let x = cpu.r32(out) as i32;
        cpu.w32(out, (x - reach) as u32);
    }
}

/// Whether a projected x (in the game's columns, `to_game_columns`) can
/// carry a marker: within the 640 columns the game's 2D has. The engine's
/// own test reaches to the wide view's right edge, past the 2D's columns,
/// and only a negative x fails it as an unsigned number.
pub fn in_game_columns(x: u32) -> bool {
    x < GAME.0 as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_positions_land_in_the_game_columns() {
        // The game's own 640 wide view: nothing moves.
        assert_eq!(side_reach(640), 0);
        assert_eq!(side_reach(320), 0);
        // 16:9 (854) and 21:9 (1120): the engine's centre 427 or 560 becomes
        // the 2D's 320, where the sight is.
        assert_eq!(427 - side_reach(854), 320);
        assert_eq!(560 - side_reach(1120), 320);
        // Markers only inside the 640 columns: a point in a side strip
        // (left: negative, right: 640 and on) gets none.
        assert!(in_game_columns(0) && in_game_columns(639));
        assert!(!in_game_columns(640) && !in_game_columns(-5i32 as u32));
    }

    #[test]
    fn a_widened_view_moves_the_projected_x() {
        let mut cpu = crate::cpu::test_cpu();
        let (edge, out) = (cpu.allocate(4), cpu.allocate(8));
        let view = ViewBlock { right_edge: edge };
        cpu.w32(edge, 853);
        cpu.w32(out, 427);
        to_game_columns(&mut cpu, &view, out);
        assert_eq!(cpu.r32(out), 320);
        cpu.w32(edge, 639);
        cpu.w32(out, 320);
        to_game_columns(&mut cpu, &view, out);
        assert_eq!(cpu.r32(out), 320, "a 4:3 view stays as it was");
    }

    #[test]
    fn each_choice_has_its_width() {
        let widths: Vec<usize> = (0..4).map(|index| width_for(index, None)).collect();
        assert_eq!(widths, [640, 768, 854, 1138]);
        assert_eq!(width_for(99, None), 640, "an unknown choice is 4:3");
        // "21:9" at 1440 is 3440x1440's shape, the widest.
        assert_eq!(canvas_width_of(shape_at(3, 1440, None)), 1146);
        assert_eq!(canvas_width_of(shape_at(3, 1080, None)), 1138);
    }

    #[test]
    fn auto_takes_the_display_within_4_3_and_43_18() {
        let auto = index_of("auto").unwrap();
        assert_eq!(width_for(auto, Some((1920, 1080))), 854);
        assert_eq!(width_for(auto, Some((2560, 1600))), 768);
        assert_eq!(width_for(auto, Some((1024, 768))), 640);
        assert_eq!(width_for(auto, Some((3440, 1440))), 1146);
        // A portrait or square display keeps 4:3, a 32:9 one stops at 3440x1440's shape.
        assert_eq!(width_for(auto, Some((1080, 1920))), 640);
        assert_eq!(width_for(auto, Some((5120, 1440))), 1146);
        // No display (headless): 4:3.
        assert_eq!(width_for(auto, None), 640);
        assert_eq!(width_for(auto, Some((0, 0))), 640);
    }

    #[test]
    fn names_are_read_in_any_case() {
        assert_eq!(index_of("16:9"), Some(2));
        assert_eq!(index_of(" AUTO "), Some(4));
        assert_eq!(index_of("32:9"), None);
    }

    #[test]
    fn each_shape_offers_its_standard_sizes() {
        let sizes = |index: usize, display: Option<(i32, i32)>| -> Vec<(usize, usize)> {
            heights_for(index, display).iter().map(|&height| size_for(index, display, height)).collect()
        };
        // 4:3 with 1024x768 (user, 2026-12-13).
        assert_eq!(sizes(0, None), [(640, 480), (800, 600), (1024, 768), (1280, 960), (1600, 1200), (1920, 1440), (2048, 1536), (2880, 2160), (3840, 2880)]);
        assert_eq!(sizes(1, None), [(1280, 800), (1440, 900), (1680, 1050), (1920, 1200), (2560, 1600)]);
        assert_eq!(sizes(2, None), [(1280, 720), (1366, 768), (1600, 900), (1920, 1080), (2560, 1440), (3840, 2160)]);
        // "21:9": the displays' own sizes (user, 2026-12-14: 3440 x 1440, not 3360).
        assert_eq!(sizes(3, None), [(2560, 1080), (3440, 1440), (5120, 2160)]);
        // Auto is the display's own size, whatever height was asked.
        let deck = Some((1280, 800));
        assert_eq!(sizes(4, deck), [(1280, 800)]);
        assert_eq!(size_for(4, deck, 1440), (1280, 800));
        // An 8K display's height is past the highest drawn.
        assert_eq!(heights_for(4, Some((7680, 4320))), [HIGHEST]);
    }

    #[test]
    fn a_fresh_start_draws_at_the_displays_size() {
        let auto = index_of("auto").unwrap();
        assert_eq!(auto, AUTO);
        let deck = Some((1280, 800));
        // The Steam Deck (user, 2026-12-13: it got 1440p).
        assert_eq!(size_for(auto, deck, DISPLAY_HEIGHT), (1280, 800));
        assert_eq!(size_for(auto, Some((2560, 1440)), DISPLAY_HEIGHT), (2560, 1440));
        // The "21:9" displays exactly; a wider one at 3440x1440's shape, a portrait one at 4:3.
        assert_eq!(size_for(auto, Some((3440, 1440)), DISPLAY_HEIGHT), (3440, 1440));
        assert_eq!(size_for(auto, Some((2560, 1080)), DISPLAY_HEIGHT), (2560, 1080));
        assert_eq!(size_for(auto, Some((5120, 1440)), DISPLAY_HEIGHT), (3440, 1440));
        assert_eq!(size_for(auto, Some((1080, 1920)), DISPLAY_HEIGHT), (2560, 1920));
        // A chosen shape: its size nearest the display's height.
        assert_eq!(size_for(0, deck, DISPLAY_HEIGHT), (1024, 768));
        assert_eq!(size_for(1, deck, DISPLAY_HEIGHT), (1280, 800));
        // No display (headless): 1920x1440 at 4:3, as before.
        assert_eq!(size_for(auto, None, DISPLAY_HEIGHT), (1920, 1440));
        assert_eq!(size_for(0, None, DISPLAY_HEIGHT), (1920, 1440));
        // A chosen height stays where it is offered, and goes to the nearest elsewhere.
        assert_eq!(size_for(0, None, 768), (1024, 768));
        assert_eq!(size_for(1, None, 768), (1280, 800));
        // Earlier versions' scale=5 (2400 high).
        assert_eq!(fit_height(0, None, 2400), 2160);
    }

    /// The one *3D resolution* row (user, 2026-12-14): the display's own size
    /// first, then every shape's standard sizes in one list.
    #[test]
    fn one_list_has_the_display_first_and_every_shapes_sizes() {
        let shown = |display: Option<(i32, i32)>| -> Vec<(usize, usize)> {
            choices(display).iter().map(|&(index, height)| size_for(index, display, height)).collect()
        };
        let all = [
            (640, 480), (800, 600), (1024, 768), (1280, 720), (1280, 800), (1280, 960), (1366, 768),
            (1440, 900), (1600, 900), (1600, 1200), (1680, 1050), (1920, 1080), (1920, 1200), (1920, 1440),
            (2048, 1536), (2560, 1080), (2560, 1440), (2560, 1600), (2880, 2160), (3440, 1440), (3840, 2160),
            (3840, 2880), (5120, 2160),
        ];
        // The Steam Deck: its 1280x800 first, and again among the 16:10 sizes (user,
        // 2026-12-14: 1920 x 1080 was missing on a 1920 x 1080 display).
        let deck = Some((1280, 800));
        assert_eq!(shown(deck)[0], (1280, 800));
        assert_eq!(shown(deck)[1..], all);
        assert_eq!(choices(deck)[0], (AUTO, DISPLAY_HEIGHT));
        let full_hd = Some((1920, 1080));
        assert_eq!(shown(full_hd)[1..], all);
        assert!(choices(full_hd).contains(&(2, 1080)));
        // A display of no standard size: its own first, then every standard one.
        assert_eq!(shown(Some((1360, 768)))[1..], all);
        let wide = shown(Some((3440, 1440)));
        assert_eq!((wide[0], wide.iter().filter(|&&size| size == (3440, 1440)).count()), ((3440, 1440), 2));
        // With no display known, the first is 1920x1440 at 4:3, and every size stays.
        assert_eq!(shown(None)[1..], all);
    }

    #[test]
    fn the_row_steps_through_the_one_list() {
        let deck = Some((1280, 800));
        // From the display's own size on, and back round to the largest.
        assert_eq!(next_choice(AUTO, deck, DISPLAY_HEIGHT, 1), (0, 480));
        assert_eq!(next_choice(AUTO, deck, DISPLAY_HEIGHT, 0), (0, 480), "a click is one on");
        assert_eq!(next_choice(AUTO, deck, DISPLAY_HEIGHT, -1), (3, 2160));
        assert_eq!(next_choice(3, deck, 2160, 1), (AUTO, DISPLAY_HEIGHT), "past the last is the display's");
        // Across the shapes: 1024x768 (4:3), then 1280x720 (16:9), then 1280x800
        // (16:10, the Deck's own size as a normal entry), then 1280x960.
        assert_eq!(next_choice(0, deck, 768, 1), (2, 720));
        assert_eq!(next_choice(2, deck, 720, 1), (1, 800));
        assert_eq!(next_choice(1, deck, 800, 1), (0, 960));
        // A setting the list doesn't hold as such starts from its nearest.
        assert_eq!(choice_of(0, deck, 700), choice_of(0, deck, 768));
        // A standard size the same as the display's is its own entry, not the display's.
        assert_ne!(choice_of(1, deck, 800), 0);
        // Auto with an earlier height (the widescreen builds saved one) is the display's.
        assert_eq!(choice_of(AUTO, deck, 1440), 0);
    }

    #[test]
    fn only_a_whole_screen_glide_view_widens() {
        assert_eq!(view_width((640, 480), true, 854), 854);
        assert_eq!(view_width((640, 480), true, 640), 640, "4:3 passes 640 through");
        assert_eq!(view_width((640, 480), false, 854), 640, "no Glide, no wider view");
        assert_eq!(view_width((320, 200), true, 854), 320, "another mode keeps its size");
    }

    #[test]
    fn the_game_sits_in_the_middle() {
        assert_eq!(margin_of(640), 0);
        assert_eq!(margin_of(854), 107);
        assert_eq!(margin_of(1120), 240);
    }
}
