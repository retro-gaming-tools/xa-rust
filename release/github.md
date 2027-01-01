Extreme Assault Recompiled: Extreme Assault (Blue Byte, 1997) as a native Windows and Linux program, translated statically from the original into Rust, on a runtime built on SDL3. The coding was done by AI (Claude, by Anthropic). The testing was done by a human.

**You need your own copy of Extreme Assault**: the English CD (E 1.1.0), the German CD (R 1.0.1), a copy patched to 1.23, or a repacked version of it. No game data is included.

## Changes in 0.8-beta

- **Joystick support**: flight sticks, throttles, pedals and the hat fly the game, beside a controller if you like. The stick flies forward and back; a throttle climbs and sinks, or the hat without one. *Strafe left* and *Strafe right* put strafing on the hat or on two buttons, on a controller too.
- **Calibrate joystick**, a row on the launcher's *Controls* tab: for a joystick that doesn't reach full speed, drifts or jerks. Move each axis to both ends, let go, done. It works with any joystick and is kept for each model.
- The twist of a joystick doesn't work reliably with every model; the README's *Known limits* says how to switch it off.
- **Change what the controller and the joystick do**: a list of all functions, on the launcher's new *Controls* tab and in the running game with the **Home** key. Choose a function and press the button or move the stick for it; it counts at once and is kept. It also counts if you changed the controls in the game's own *Adjust Controls* before: with a controller or joystick connected, each start uses the port's list. Your own keys come back when you start without one.
- **MIDI music on an FM card**: the launcher's new *Sound* tab plays the game's MIDI music on an emulated OPL3 or AdLib card with the game's own instruments, instead of the soundfont (still the default). Set *Music* to MIDI in the game's *Sound Setup* to hear it. On the command line, `--midi-music=opl3` or `adlib`.
- **Scaling**: a new row on the launcher's *Graphics* tab: *Fit to screen* (as before) or *Actual size*, which shows a picture smaller than your screen unscaled, with black around it.
- **Flying works without a controller from the first start**: a fresh copy gets the original's keys (arrows, A and Z, Ctrl) when no controller is connected. Before, it was set to the controller only, and keys had to be assigned first. Keys you set yourself are kept. It also works in a copy you played with a controller before.
- Software renderer: *Resolution Setup* keeps every low-resolution method you choose for the next start (four were forgotten), and the three that don't work (two with purple pictures, and the MMX one, which stopped the game) are greyed out.
- Picking a folder beside a repacked game's parts, such as one with videos, no longer starts that game.
- On a computer without a usable graphics card, a piece of the sky could be missing at 21:9 and the HUD's top panels turned white there.
- Anti-aliasing is on **F3** and VSync on **F9** now, since F6 and F7 are the game's own keys. Keys you chose yourself on the *Hotkeys* tab are kept.
- The program has a new icon, with the letters **EA**.

The full history is in `CHANGELOG.md`.

## Downloads

- `extreme-assault-rust-0.8-beta-windows-x64.zip`: unzip anywhere and start the program. Windows may warn that the program is from an unknown publisher, because it isn't code-signed: choose "More info", then "Run anyway".
- `extreme-assault-rust-0.8-beta-linux-x64.AppImage`: make it executable and start it.
- `extreme-assault-rust-0.8-beta-SHA256SUMS.txt`: checksums of both.

In the launcher, pick your disc image or game folder, or drop it onto the window.

## Features

- The 3Dfx Glide renderer, drawn by the port on the GPU (OpenGL 3.3, with the CPU standing in where there's none), at higher resolutions than the original, with no 3Dfx card or Glide wrapper. The original software renderer is still available.
- Widescreen (16:10, 16:9 and 21:9) and anti-aliasing for the Glide renderer.
- The original start-up options in the launcher.
- Controller, joystick, keyboard and mouse, with the controller's and the joystick's functions to change in the launcher and in the game.
- CD music, and MIDI music through a soundfont or an emulated FM card.

## Status

This is an early release. The German disc has no Glide program of its own: the launcher adds one from Blue Byte's German 3Dfx patch (1.10, `xa_r110.zip`, which you download yourself), on the row *Add the 3dfx patch*. If something doesn't work, please open an issue and attach `extreme-assault-rust.log` from beside the program.

## Checking these files

GitHub built these files from the tagged source with `./build.sh`, in the workflow run linked to this release. Each file has a provenance attestation:

    gh attestation verify <file> --repo retro-gaming-tools/xa-rust

You can also build the release yourself with `./build.sh`.

## Legal

This is a fan project. It isn't affiliated with or endorsed by Ubisoft or Blue Byte. The recompiler, runtime, mods and build are MIT-licensed. The translated game code isn't licensed, because it belongs to the game's rights holders.
