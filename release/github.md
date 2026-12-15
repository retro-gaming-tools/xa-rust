Extreme Assault Recompiled: Extreme Assault (Blue Byte, 1997) as a native Windows and Linux program, translated statically from the original into Rust, on a runtime built on SDL3. The coding was done by AI (Claude, by Anthropic). The testing was done by a human.

**You need your own copy of Extreme Assault**: the English CD (E 1.1.0), the German CD (R 1.0.1), a copy patched to 1.23, or a repacked version of it. No game data is included.

## Changes in 0.7-beta

- **Widescreen** for the 3Dfx (Glide) version: at 16:10, 16:9 or 21:9 it shows more of the world at the sides, nothing stretched. The cockpit, HUD, menus and briefings stay 4:3 in the middle; the HUD isn't adjusted to widescreen yet. Aiming and the target markers stay where they belong.
- **One *3D resolution* row**: the first choice, and the default, is your display's own size and shape (a Steam Deck starts at 1280 x 800), then every standard size of 4:3, 16:10, 16:9 and 21:9 (2560 x 1080, 3440 x 1440, 5120 x 2160). A display wider than 21:9, such as 32:9, gets bars at the sides instead of a fisheye view. `--aspect=` and `--height=` pick a size on the command line.
- Menus and briefings fill the display's height at any size, with black at the sides.
- **Anti-aliasing** (MSAA 2x, 4x or 8x) smooths the edges of the Glide renderer's 3D on the graphics card: a row on the launcher's *Graphics* tab, **F6** while you play, or `--msaa=` on the command line. Off by default.
- **The launcher has tabs**: *Main*, *Graphics*, *Hotkeys* and *Advanced*, changed with LB and RB, Q and E, Page Up and Page Down, Ctrl+Tab or a click. *Start game* and *Quit* stay at the bottom of every tab. The text uses retro bitmap fonts with accents, and the title sits on a plate.
- *Skip launcher next time* and the original's three start-up options are on the *Advanced* tab.
- **VSync is off by default**, with a row on the *Graphics* tab beside F7. A choice saved by an earlier version is kept.
- *Quit* in the launcher keeps the settings too, as *Start game* does.
- The new frame counter (F10): a card with the frames per second, the average frame time and a graph of the last 60 frames.
- In the German game, resetting the controls in Adjust Controls shows the message about the controller again, and the next start brings the controller's layout back.
- The message after resetting the controls shows its pointer at once, and the mouse and the controller's sticks move it.
- Thin dark lines that flickered across the HUD at 1080 lines are gone.
- A copy whose programs hold the same code as a supported version, but differ elsewhere, starts with a warning that it's untested, instead of being refused.
- A translation error is fixed: 58 block copies in each program copied only a few bytes.
- A crash is written to `extreme-assault-rust.log` with its details, a memory request too large is refused cleanly, and a full disk is reported.
- A repacked game no longer starts from a copy of its installed game without the CD ("NO EXTREME ASSAULT CD found").

The full history is in `CHANGELOG.md`.

## Downloads

- `extreme-assault-rust-0.7-beta-windows-x64.zip`: unzip anywhere and start the program. Windows may warn that the program is from an unknown publisher, because it isn't code-signed: choose "More info", then "Run anyway".
- `extreme-assault-rust-0.7-beta-linux-x64.AppImage`: make it executable and start it.
- `extreme-assault-rust-0.7-beta-SHA256SUMS.txt`: checksums of both.

In the launcher, pick your disc image or game folder, or drop it onto the window.

## Features

- The 3Dfx Glide renderer, drawn by the port on the GPU (OpenGL 3.3, with the CPU standing in where there's none), at higher resolutions than the original, with no 3Dfx card or Glide wrapper. The original software renderer is still available.
- Widescreen (16:10, 16:9 and 21:9) and anti-aliasing for the Glide renderer.
- The original start-up options in the launcher.

## Status

This is an early release. The German disc has no Glide program of its own: the launcher adds one from Blue Byte's German 3Dfx patch (1.10, `xa_r110.zip`, which you download yourself), on the row *Add the 3dfx patch*. If something doesn't work, please open an issue and attach `extreme-assault-rust.log` from beside the program.

## Checking these files

GitHub built these files from the tagged source with `./build.sh`, in the workflow run linked to this release. Each file has a provenance attestation:

    gh attestation verify <file> --repo retro-gaming-tools/xa-rust

You can also build the release yourself with `./build.sh`.

## Legal

This is a fan project. It isn't affiliated with or endorsed by Ubisoft or Blue Byte. The recompiler, runtime, mods and build are MIT-licensed. The translated game code isn't licensed, because it belongs to the game's rights holders.
