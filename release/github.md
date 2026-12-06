Extreme Assault Recompiled: Extreme Assault (Blue Byte, 1997) as a native Windows and Linux program, translated statically from the original into Rust, on a runtime built on SDL3. The coding was done by AI (Claude, by Anthropic). The testing was done by a human.

**You need your own copy of Extreme Assault**: the English CD (E 1.1.0), the German CD (R 1.0.1), a copy patched to 1.23, or a repacked version of it. No game data is included.

## Changes in 0.62-beta

- **A repacked version of the game works.** Repacks made for DOSBox keep the patched game (1.23 for Glide, 1.22 for software) in one folder and the CD in another, as an `.iso` with an Ogg file for each audio track. Choose the folder that holds both: the launcher says "repacked", Start puts the game together once, and the CD music plays from the Ogg files, which stay where they are. Saves are kept in the port's own folder, not in the repack.
- `./regenerate.sh` works for this game. It takes one or more folders, finds each of the game's programs in them by SHA-256 (the installed game, an unpacked disc, the files of the 3Dfx patch), checks every program it finds against its folder in `programs/`, and lists the others as not checked, so a copy of one version is enough. `./changes.sh` gives a line for each program instead of the translated code.
- `programs/xa_3dfx/src/code/chunk_010.rs`, a file from an earlier translation that nothing used, is removed.
- Scratching and crackling in the sound is fixed: a little less sound was made than the sound card played, and the gaps that left were audible. This was worst while the game loads.
- The launcher's row *3D drawn by* is gone: the graphics card draws the Glide renderer's 3D wherever it has OpenGL 3.3, and an earlier choice of *CPU* no longer counts. Without OpenGL 3.3 the CPU still draws by itself, and `extreme-assault-rust.log` says which of the two draws.
- Launcher texts that ran off the window or lost their beginning are shown whole, such as on the *Hotkeys...* page.
- **F7** turns VSync off and on while you play, with a short note saying which, and the choice is kept for the next start. It's on by default. The key can be moved on the launcher's *Hotkeys...* page, and `--vsync=off` or `--vsync=on` on the command line works too.
- VSync no longer tears a frame that comes too late: it waits for the next refresh. If a slow machine drops to half the screen's rate, turn VSync off with F7.
- Starting in fullscreen no longer shows the game for a moment as a window first, and the first pictures are placed for the full screen from the start.
- The launcher shows error messages in full, on a page of their own, where it used to cut them to one line, with a button that copies the message to the clipboard. *Start game* shows the message again.
- A change of the *Files kept* row counts at once: a disc unpacked or copied right after it no longer goes to the old place.

The full history is in `CHANGELOG.md`.

## Downloads

- `extreme-assault-rust-0.62-beta-windows-x64.zip`: unzip anywhere and start the program. Windows may warn that the program is from an unknown publisher, because it isn't code-signed: choose "More info", then "Run anyway".
- `extreme-assault-rust-0.62-beta-linux-x64.AppImage`: make it executable and start it.
- `extreme-assault-rust-0.62-beta-SHA256SUMS.txt`: checksums of both.

In the launcher, pick your disc image or game folder, or drop it onto the window.

## Features

- The 3Dfx Glide renderer, drawn by the port on the GPU (OpenGL 3.3, with the CPU standing in where there's none), at higher resolutions than the original, with no 3Dfx card or Glide wrapper. The original software renderer is still available.
- The original start-up options in the launcher.

## Status

This is an early release. The German disc has no Glide program of its own: the launcher adds one from Blue Byte's German 3Dfx patch (1.10, `xa_r110.zip`, which you download yourself), on the row *Add the 3dfx patch*. If something doesn't work, please open an issue and attach `extreme-assault-rust.log` from beside the program.

## Checking these files

GitHub built these files from the tagged source with `./build.sh`, in the workflow run linked to this release. Each file has a provenance attestation:

    gh attestation verify <file> --repo retro-gaming-tools/xa-rust

You can also build the release yourself with `./build.sh`.

## Legal

This is a fan project. It isn't affiliated with or endorsed by Ubisoft or Blue Byte. The recompiler, runtime, mods and build are MIT-licensed. The translated game code isn't licensed, because it belongs to the game's rights holders.
