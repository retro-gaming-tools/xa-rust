//! The launcher's *Scaling* row: the picture as large as fits the window or display, or in its
//! actual size, each of its pixels one of the screen's, with black around it (GitHub
//! lol2-god-rust #3; every port, user 2027-01-01). A runtime asks `actual_area` before it fits
//! the picture its own way.

/// An area of a window: x, y, width and height.
pub type Area = (i32, i32, i32, i32);

/// The row's name in the launcher.
pub const ROW: &str = "Scaling";

/// The row's value.
pub fn label(actual: bool) -> &'static str {
    if actual { "Actual size" } else { "Fit to screen" }
}

/// What the row's choice means, under the launcher's footer. `display_sized`: the picture is
/// drawn as large as the display, so there is nothing smaller to show unscaled.
pub fn hint(actual: bool, display_sized: bool) -> &'static str {
    match (actual, display_sized) {
        (false, _) => "As large as the window or display",
        (true, false) => "Unscaled, with black around it",
        (true, true) => "Needs a 3D resolution below the display's",
    }
}

/// The value in the settings file and of `--scaling=`.
pub fn name(actual: bool) -> &'static str {
    if actual { "1:1" } else { "fit" }
}

/// Whether a saved or given value asks for the actual size.
pub fn named(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case(name(true))
}

/// The variable the loader sets for the video code when the actual size is chosen.
pub const VARIABLE: &str = "RECOMP_SCALING";

/// Whether the actual size was chosen for this run.
pub fn chosen() -> bool {
    std::env::var_os(VARIABLE).is_some_and(|value| value.to_str().is_some_and(named))
}

/// Where a picture of this size goes in a window of this many pixels when its actual size is
/// asked for: in the middle, unscaled. None when it wasn't asked for, or the picture is larger
/// than the window, which then shows it as large as fits.
pub fn actual_area(window: (i32, i32), picture: (i32, i32), actual: bool) -> Option<Area> {
    let (width, height) = picture;
    (actual && width <= window.0 && height <= window.1).then(|| ((window.0 - width) / 2, (window.1 - height) / 2, width, height))
}

/// An area of a window in pixels as one in points, which the mouse's events count in. `pixels`
/// and `points` are the window's size in each; they differ where the display is scaled.
pub fn in_points(area: Area, pixels: (i32, i32), points: (i32, i32)) -> Area {
    let scaled = |value: i32, pixels: i32, points: i32| (value as f64 * points as f64 / pixels.max(1) as f64).round() as i32;
    let across = |value| scaled(value, pixels.0, points.0);
    let down = |value| scaled(value, pixels.1, points.1);
    (across(area.0), down(area.1), across(area.2).max(1), down(area.3).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GitHub issue #3: 1600x1200 on a 2560x1440 display, unscaled in the middle.
    #[test]
    fn the_actual_size_is_the_picture_unscaled_in_the_middle() {
        assert_eq!(actual_area((2560, 1440), (1600, 1200), true), Some((480, 120, 1600, 1200)));
        assert_eq!(actual_area((2560, 1440), (2560, 1440), true), Some((0, 0, 2560, 1440)));
        assert_eq!(actual_area((2560, 1440), (1600, 1200), false), None);
        // Larger than the window: it's fitted instead.
        assert_eq!(actual_area((1280, 960), (1600, 900), true), None);
        assert_eq!(actual_area((1920, 900), (1600, 1200), true), None);
    }

    /// On a display scaled to 150% the mouse counts in points of a pixel and a half.
    #[test]
    fn the_mouse_gets_the_area_in_points() {
        let area = (480, 120, 1600, 1200);
        assert_eq!(in_points(area, (2560, 1440), (2560, 1440)), area);
        assert_eq!(in_points(area, (2560, 1440), (1707, 960)), (320, 80, 1067, 800));
        assert_eq!(in_points((0, 0, 1, 1), (0, 0), (0, 0)), (0, 0, 1, 1));
    }

    #[test]
    fn the_saved_value_reads_back() {
        for actual in [false, true] {
            assert_eq!(named(name(actual)), actual);
        }
        assert!(!named(""));
        assert_eq!([label(false), label(true)], ["Fit to screen", "Actual size"]);
        // The hint fits under the launcher's footer in the small font.
        for (actual, display_sized) in [(false, false), (true, false), (true, true)] {
            assert!(crate::font::SMALL.text_width(hint(actual, display_sized)) <= 300.0);
        }
    }
}
