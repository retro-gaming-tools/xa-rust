# Extreme Assault, recompiled

A native Windows and Linux version of Extreme Assault, made by translating the game's original DOS programs statically into Rust, on a new runtime built on SDL3. The version is in `VERSION`, and releases are at https://github.com/retro-gaming-tools/xa-rust/releases.

The coding was done by AI (Claude, by Anthropic). The testing was done by a human.

**No game data is included.** You need Extreme Assault by Blue Byte: the English CD (version E 1.1.0), the German CD (R 1.0.1), or a copy patched to version 1.23. The program reads the game's files from your copy when it starts, and checks every program file by SHA-256 before it runs.

## Enhancements

- **Native on Windows and Linux** (AppImage): no DOSBox or compatibility settings.
- **Higher 3D resolution**: the 3Dfx (Glide) version from 640 x 480 up to 3840 x 2880 at 60 frames a second, drawn on the graphics card, with no 3Dfx card or Glide wrapper.
- **Controller support**: a twin-stick layout for flying, set up and calibrated by the port, and the pointer in the menus ([controls](#controller)).
- **3Dfx graphics for the German CD**: the port adds Blue Byte's 3Dfx patch, which today's Windows can't run.
- **No installation**: pick a disc image, the disc's files, an installed game or a repacked game's folder. CD music plays straight from the image.
- **Fullscreen or window**, switched with F11 at any time.
- **A launcher** in the look of the game's menus, which finds and checks your game files.
- **VSync on or off**, switched with F7 while you play.

## The launcher

![The launcher](release/launcher.png)

The launcher opens before the game. Your choices are saved in `extreme-assault-rust.settings.ini` beside the program (beside the `.AppImage` file on Linux; see *Files kept* under *Advanced settings*), and `--play` on the command line skips the launcher.

- **Game files**: where your copy of the game is. Click *Choose folder...* or press Enter to pick a folder, or drop a folder or disc image onto the window. The line below it says which version was found, or what's missing.
- **Choose a disc image or game file**: pick a disc image or any file of the game.
- **Add the 3dfx patch**: only for the German disc without Glide. Pick Blue Byte's German 3Dfx patch, `xa_r110.zip` (from https://www.patches-scrolls.de/patch/1516/7/24201; the port doesn't download it), or drop it onto the window. See *German CD and the 3Dfx patch* below.
- **3D resolution**: the size the Glide renderer draws the 3D view at, from the original 640 x 480 upwards. With the Software renderer it's greyed out.
- **Display**: *Window* or *Fullscreen*.
- **Renderer**: *Glide* (`XA_3DFX.EXE`, drawn by the port) or *Software* (`XA.EXE`, the game's own renderer). Renderers the chosen copy doesn't have are skipped, such as Glide on the German disc.
- **Skip launcher next time**: *On* starts the game straight away from then on. `--launcher` on the command line, or Shift held while the port starts, brings the launcher back.
- **Hotkeys...**: change the port's own keys (fullscreen, frame counter, VSync): choose a row, press the new key or controller button (B cancels); Delete, Backspace or X turns a hotkey off, and *Reset to defaults* brings back F11, F10 and F7.
- **Advanced settings...** opens a second page, described below.
- **Start game** and **Quit**. When something is wrong with the game files, or unpacking or copying a disc or adding the 3dfx patch fails, the whole message is shown on a page of its own (Up and Down or the wheel scroll a long one); *Start game* shows it again. *Copy to clipboard* on that page (or C, or X on a controller) copies the message with the version number, to paste into a report; on Linux, paste it before closing the launcher unless your desktop keeps a clipboard history.

### Advanced settings

The defaults suit most machines. *Back* or Escape returns to the first page.

- **Only 256-colour modes**, **Only low resolutions** and **Fixed texture memory**: the original's start-up options, described under *Supported versions*. Off by default.
- **Files kept** (Linux only): *Beside program* (the default: `extreme-assault-rust.settings.ini`, `extreme-assault-rust.log` and unpacked or copied discs beside the `.AppImage`) or *Home (XDG)* (`~/.config/extreme-assault-rust` for the settings, `~/.local/share/extreme-assault-rust` for the log and the discs, or under `$XDG_CONFIG_HOME` and `$XDG_DATA_HOME`; for AppImage managers that keep all AppImages in one folder). `--xdg` on the command line does the same. The choice is remembered. A change counts at once and saves the settings; files already there aren't moved, and the running program's log stays where it was opened.

The launcher works with the mouse, the keyboard (arrow keys to choose and change, Enter to confirm, Escape to quit) and a controller (d-pad to choose and change, A to confirm, Start to start the game, B to quit).

In the game, **F11** switches between fullscreen and a window, and **F10** shows or hides a frame counter. The port starts in fullscreen unless the launcher's Display row says Window. **F7** turns VSync off and on, with a short note saying which: on (the default) shows each picture at the screen's refresh, so none is torn, and a frame that comes too late waits for the next refresh; off shows each picture at once, and it can tear (try it if a slow machine drops to half the screen's rate). The choice is kept for the next start, and `--vsync=off` or `--vsync=on` on the command line sets it too. **The hotkeys belong to the port**: the game never sees them, so they can't be used for anything in the game. Move or turn them off with the launcher's *Hotkeys...* row if you need those keys.

## Supported versions

The game came as two programs: `XA_3DFX.EXE` for 3Dfx (Glide) cards and `XA.EXE`, the software renderer. The port carries both, checks the one it starts by SHA-256, and lets you choose in the launcher (*Renderer*: Glide or Software). It supports:

| Version | Glide (`XA_3DFX.EXE`) | Software (`XA.EXE`) | Where it comes from |
|---|---|---|---|
| English CD, E 1.1.0 | `7abb3557…` | `746bb06b…` | The English disc, as a disc image (`.cue`/`.bin`) or its files |
| Patched 1.23 / 1.22 | `c24019df…` (1.23) | `952c865f…` (1.22) | An installed game with Blue Byte's updates applied |
| Repacked 1.23 / 1.22 | `c24019df…` (1.23) | `952c865f…` (1.22) | A repacked game: the patched install and the English CD (as an `.iso` and Ogg files) in one folder; see *Starting* |
| German CD, R 1.0.1 | `24f23a78…` (R 1.1.0, from the 3Dfx patch) | `e69a0492…` | The German disc, as a disc image or its files; for Glide, with the German 3Dfx patch added |

The full SHA-256 values:

| Version | Program | SHA-256 |
|---|---|---|
| English CD, E 1.1.0 | `XA_3DFX.EXE` | `7abb3557fa36c5425e6b6f5cf2d630609e3c4edce229cd20d84bd5bb7aa224bb` |
| English CD, E 1.1.0 | `XA.EXE` | `746bb06b1a1ac1e7ea15a1b64ccdb469048ecfd6084d6cec810a25c139519a7c` |
| Patched 1.23 | `XA_3DFX.EXE` | `c24019dfd7641911cc090f58d0cd663772394d44cd770be4e5bed8969cc7e67b` |
| Patched 1.22 | `XA.EXE` | `952c865f2fcbb0abf1f7ecdb3f9e0433f0db837cf92381c3e97bd5395eeb35fb` |
| German 3Dfx patch, R 1.1.0 | `XA_3DFX.EXE` | `24f23a78015595cd8b53c04e3a3bf96a48d055f18fc0c29faecc6df1c947f000` |
| German CD, R 1.0.1 | `XA.EXE` | `e69a049251c8ade591adb5e5ee02fed8b05d3313ba86ab4e6cd02408fbefd725` |

To see your program's value, open a terminal in the folder that holds it and run `sha256sum XA.EXE` (Linux), `Get-FileHash XA.EXE` (Windows PowerShell) or `certutil -hashfile XA.EXE SHA256` (Windows Command Prompt), and the same for `XA_3DFX.EXE`. `extreme-assault-rust.log`, beside the port's program, also lists the value of each program the port checked, from a folder or a disc image.

The German disc has no Glide program of its own: the launcher adds the one from Blue Byte's German 3Dfx patch. Other patch levels and other languages' discs aren't supported: their programs differ, and the launcher says which version it found.

- **Glide** is drawn by the port at the resolution you choose (*3D resolution*), on the graphics card through OpenGL 3.3. Without it, or with only a software OpenGL, the processor draws, which is slower at high resolutions; `extreme-assault-rust.log` says which of the two draws.
- **Software** is the game's own renderer, at the game's own resolutions. Choose them in the game: *Options*, *Resolution Setup* lists all of its low- and high-resolution methods, in 256 colours or HiColor, as on a real VESA card.
- The original's start-up options are rows on the launcher's advanced page, since a modern machine doesn't need them: *Only 256-colour modes* (`forbid16bitcolor`, what `LOWCOL.BAT` did), *Only low resolutions* (`forbidhires`, what `LOWMEM.BAT` did) and *Fixed texture memory* (`forbidautoalloc`). They're off by default, as with `START.BAT`. Two options aren't offered: `nonetwork`, because the port has no IPX network to switch off, and `ff` for force-feedback joysticks, which the port doesn't drive.

### Files Glide needs

For Glide, the game folder needs `XA_3DFX.EXE` with one of the hashes in the table above. Nothing else from a 3Dfx patch is needed:

- **English CD 1.1.0:** everything is on the disc. Use the disc image or the disc's files as they are; no patch.
- **Patched 1.23:** use the folder Blue Byte's update left behind, with its `XA_3DFX.EXE` (`c24019df…`) and the `DATA` folder of the install. The update's `XA.EXE` (1.22) is the software program. The game needs its CD as well, unless it's in a repacked game's folder (see *Starting*).
- **`GLIDE2X.OVL` isn't needed.** That was the driver for a real Voodoo card; the port draws Glide itself and never loads it. It can be missing, or be another Glide wrapper's file.
- **The 3Dfx cockpit pictures** (`DATA\GLOBAL\COCKPIT\3DFX\*.RLE`) come with the English disc and the install; keep them in place.
- **German CD 1.0.1:** see the next section.

### German CD and the 3Dfx patch

The German disc came with the software renderer only. Blue Byte's German 3Dfx patch (1.10) added Glide, but its patcher is a 16-bit DOS program that today's Windows can't run. The port does its work instead:

1. Download `xa_r110.zip` from https://www.patches-scrolls.de/patch/1516/7/24201. The port never downloads anything itself.
2. Choose the German disc (image or files) in the launcher. A row *Add the 3dfx patch* appears.
3. Pick the downloaded `xa_r110.zip` there, or drop it onto the window. `XA_R110.EXE` or its `PATCH.EXE` work too.

The port checks the patch by SHA-256, unpacks it, and writes `XA_3DFX.EXE` (`24f23a78…`), `GLIDE2X.OVL`, the 3Dfx cockpit pictures and the patch's changes to `GFX.CHR`, `INGAME.CHR`, `VORHLT.DAT` and `VORHLTLO.DAT` into the game folder, each checked by SHA-256 too. A disc image is unpacked first (see *Starting*). The renderer then switches to Glide. The patch's `XA.EXE` (1.10's software program) isn't written: the port keeps the disc's 1.0.1 for software. Without the launcher, `--add-patch=xa_r110.zip` on the command line does the same.

The patch is Pocket Soft's .RTPatch; the port reads it as worked out by [rtptool](https://github.com/bwrsandman/rtptool) (MIT licence).

## Starting

You don't install the game. In the launcher, pick your disc image, the game's folder or any file in it, or drop it on the window.

A disc image is unpacked once, into an `extreme-assault-rust-game` folder beside the program (or in `~/.local/share/extreme-assault-rust` with *Files kept* set to *Home (XDG)*), or into one named for the version too (such as `extreme-assault-rust-game-german-cd-1-0-1`) when the first holds something else, so each version keeps its own saves. A `game` folder that an earlier version made keeps being used. The launcher remembers the image and offers the renderers that version has. Keep the image where it is: its CD music plays straight from it. A freshly unpacked disc starts with CD music and the controller switched on; a patched install keeps its own settings, except that controls still at the disc's defaults get the controller layout below.

### A repacked game

Some repacks of the game, made to run in DOSBox, keep the installed, patched game (1.23 for Glide, 1.22 for software) in one folder and the CD in another: an `.iso` of the data track, a `.cue` sheet, and an Ogg file for each audio track. The installed game is only a part of the game, so it needs the CD, which a DOSBox repack mounts as a drive. Pick the folder that holds both, such as `HDD/BLUEBYTE/EXTREME` and `CD` side by side, in the launcher. It says "repacked" in the line under *Game files*, and Start does the rest: the `.iso` is unpacked once, as for any disc, with the installed game's files over it, and the CD music plays from the Ogg files, which stay where they are. Saves and settings are in the folder it makes, not in the repack. The CD has to be the English disc (E 1.1.0).

## What works

- The menus, briefings and missions of all six zones, with each supported version.
- The Glide and software renderers.
- Saving and loading, and saves made with the original.
- Sound effects, CD music and MIDI music.
- Mouse and keyboard.

### Controller

The controller is the game's 4-button joystick, already calibrated. In missions:

| Control | Does |
|---|---|
| Left stick | Forward and back, strafe left and right |
| Right stick | Turn left and right |
| LT / RT | Down / up |
| LB | Smart bomb |
| RB | Freeze bomb |
| D-pad | Look left, right, up and down (cockpit views); let go to look ahead |
| A, B, X, Y | The joystick's four buttons: fire, select target, rocket, change weapon (as the game's Adjust Controls screen binds them) |
| Start | Escape: the game's menu, and the question whether to quit |
| Back | Answers "yes" to that question (Y, or J in the German game) |
| Back, held for a second | F12: ends a won mission and goes on to the next |

In the menus the D-pad is the arrow keys.

In the menus the left stick moves the pointer (the right stick slowly), A clicks and B right-clicks.

VSync (**F7** on the keyboard) has no button of its own; give it one with the launcher's *Hotkeys...* row.

If the game's controls are reset in Adjust Controls, they're the disc's again (forward and back on the keyboard, height on the left stick) until the next start, which brings back the layout above. Controls you set yourself there stay as they are.

## Known limits

- Radar zoom, the look-back view and the outside views stay on the keyboard.
- A patched install picked on its own can't use a disc image as its CD, only one in a repacked game's folder (see *A repacked game*).
- No network play or force feedback.
- The picture is 4:3.

If something doesn't work, please open an issue and attach `extreme-assault-rust.log`, which is beside the program (beside the `.AppImage` file on Linux, or in `~/.local/share/extreme-assault-rust` with *Files kept* set to *Home (XDG)*). After starting again, it's `extreme-assault-rust-previous.log`.

## Why the source is here

So you don't have to trust a download. Everything that makes the release is in this repository:

- `programs/`: the game's code, translated to Rust by the recompiler, a folder for each program, and `src/`, which starts them. Don't edit them by hand: they're regenerated.
- `mods/`: hand-written Rust that replaces some of the game's functions (see below).
- `runtime/`: the hand-written runtime: the CPU state, the DOS functions the game calls, video, sound and input on SDL3, and the launcher.
- `recompiler/`: the static recompiler that wrote `programs/` and `src/`.
- `build/`, `build.sh`, `regenerate.sh`: the Docker build for the release, and the check that the code matches your game.
- `.github/workflows/build.yml`: GitHub builds the release from a tagged commit, with build provenance.
- `CHANGELOG.md`: what changed in each version, and `changes.sh`, which shows the full diff between two versions.

## Building

You need Docker, and nothing else.

    ./build.sh

This builds an image with pinned tools (Rust, MinGW, SDL3, appimagetool), then the Windows zip and the Linux AppImage, into `dist/`.

## Checking the code against your game

    ./regenerate.sh /path/to/your/game [/another/folder ...]

This builds the recompiler, runs it on your copy of the game with the settings in `recomp.json`, and compares the result with the rest of this repository. The game has a program for each of its versions, and you will have only some of them. The script finds each program by its SHA-256 in the folders you give it, subfolders included (the installed game, an unpacked disc, the files of a patch), checks every one it finds against its folder in `programs/`, and lists the others as not checked. No difference means the code of the programs you have is exactly what the recompiler makes from them.

## Checking a release

Release files built by GitHub carry a provenance attestation. With the GitHub CLI:

    gh attestation verify <file> --repo retro-gaming-tools/xa-rust

It tells you which workflow run and which commit built the file.

## Comparing versions

Each version has a tag `v<version>`, such as `v0.5-beta`.

    ./changes.sh 0.5-beta 0.6-beta > changes.diff

This lists the changelog entries, the commits and the files that changed, then the diff of everything written by hand: the runtime, the mods, the recompiler and the build. The translated code in `programs/` is only summarised, with a line for each program, because a regeneration rewrites much of it. Add `--code` for its full diff.

## Mods

Each `.rs` file in `mods/` is hand-written Rust, and a `pub fn f_XXXXXXXX(cpu: &mut Cpu)` in one replaces the game's function at that address everywhere. The translated original stays callable as `o_XXXXXXXX`. Start a mod file with `use crate::code::*;` and `use recomp_runtime::Cpu;`. A line `//! launcher: LABEL` gives the mod an On/Off row in the launcher (`launcher-off:` for one that starts off, `launcher-advanced:` for one on the advanced page), and its functions then begin with `if !host::mod_enabled(cpu, "FILE") { return o_XXXXXXXX(cpu); }`.

## Licence

The recompiler, the runtime, the mods and the build scripts are under the MIT licence in `LICENSE`.

MIDI music is played by [rustysynth](https://github.com/sinshu/rustysynth) (MIT) with the GeneralUser GS sound bank v2.0.3 by S. Christian Collins (https://www.schristiancollins.com), which is built into the program. Its licence is in `runtime/assets/GeneralUser-GS-LICENSE.txt`.

The code in `programs/` is translated from the program files of the original game, including the Watcom C runtime they come with. That code belongs to its rights holders, so no licence is granted for it here. This project isn't affiliated with or endorsed by them. Please buy the game.

Generated for `extreme-assault` by the recompiler in `recompiler/`.
