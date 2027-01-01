# Changelog

Newest first. Each version has a tag `v<version>`, and `./changes.sh <old> <new>` shows the full diff between two of them.

## 0.8-beta (2027-01-01)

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

## 0.7-beta (2026-12-15)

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

## 0.62-beta (2026-12-06)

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

## 0.61-beta (2026-11-29)

- The game can play from a real CD or DVD drive: choose the drive (or a file on the disc) as the game.
- Disc images are recognised more reliably.
- *Skip launcher next time*: a new launcher row that starts the game straight away from then on. `--launcher`, or Shift held while the port starts, brings the launcher back.
- *Hotkeys...*: the port's own keys (fullscreen F11, frame counter F10) can be moved to other keys or controller buttons, or turned off.
- Glide on the graphics card uses 16x anisotropic filtering on textures the game filters.
- The settings and the log are named after the program: `extreme-assault-rust.settings.ini` and `extreme-assault-rust.log`, so two ports in one folder keep their own. An existing `settings.ini` is still read.
- The log records the command line and the SHA-256 value of each game program the port checked.
- The README lists the programs' full SHA-256 values and how to check them, and says that the F keys the port keeps can't be used in the game.
- A new controller layout in missions: the left stick flies forward and back and strafes, the right stick turns, LT and RT go down and up, LB fires the smart bomb and RB the freeze bomb, and the D-pad looks around the cockpit. RB no longer shows the frame counter.
- Holding Back for a second ends a won mission, as F12 does. A short press of Back answers "yes" to the game's questions (Y, or J in the German game).
- The controller's pointer reaches the whole menu screen. It stopped in a box in the upper part.
- After *Reset to Default* in Adjust Controls, a message in the look of the game's menus says that the controller's layout works again after a restart, and the next start brings it back.

## 0.56-beta (2026-11-22)

- A chosen disc image starts its own version: the German disc could start an English game that was unpacked earlier. Each version keeps its own folder and saves.
- The launcher offers only the renderers the chosen disc has, and remembers the disc image's path.
- A folder that holds only a disc image can be chosen as the game.
- The software renderer works on a German copy with the 3Dfx patch. It stopped with error 71.
- `recomp.log` beside the program records the launcher's steps, the game's output and any crash, to attach to an issue. A message names it when the game stops with an error. The run before's is kept as `recomp-previous.log`.
- Fixed a memory bug that could cut data short when the game resized a block of memory.
- The README lists the supported versions and known limits in the same form as the other ports, and says that the original programs are DOS programs.
- The licence now excludes the translated game code in `programs/`. It named only `src/code/`, which this port doesn't use.

## 0.55-beta (2026-11-21)

- **Glide for the German CD (R 1.0.1).** The German disc came with the software renderer only, and Blue Byte's German 3Dfx patch (1.10, `xa_r110.zip`) uses a 16-bit DOS patcher that today's Windows can't run. The port now unpacks the patch itself: download `xa_r110.zip` from https://www.patches-scrolls.de/patch/1516/7/24201, choose the German disc in the launcher, and pick or drop the file on the new row *Add the 3dfx patch*. The port never downloads anything. It checks the patch and every file it writes by SHA-256, unpacks a disc image first, and switches the renderer to Glide. `--add-patch=xa_r110.zip` does the same without the launcher.
- The patch's Glide program (`XA_3DFX.EXE` R 1.1.0, `24f23a78…`) is recompiled with the others, with its sound, and runs at 60 frames a second like the other Glide versions.
- The patch format (Pocket Soft's .RTPatch) is read as worked out by [rtptool](https://github.com/bwrsandman/rtptool) (MIT licence).

## 0.5-beta (2026-11-20)

The first public release.
