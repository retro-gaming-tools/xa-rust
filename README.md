# Extreme Assault, recompiled

A native Windows and Linux version of Extreme Assault, made by translating the game's original DOS programs statically into Rust, on a new runtime built on SDL3. The version is in `VERSION`, and releases are at https://github.com/retro-gaming-tools/xa-rust/releases.

The coding was done by AI (Claude, by Anthropic). The testing was done by a human.

**No game data is included.** You need Extreme Assault by Blue Byte: the English CD (version E 1.1.0), the German CD (R 1.0.1), or a copy patched to version 1.23. The program reads the game's files from your copy when it starts, and checks every program file by SHA-256 before it runs.

## Enhancements

- **Native on Windows and Linux** (AppImage): no DOSBox or compatibility settings.
- **Higher 3D resolution**: the 3Dfx (Glide) version from the original 480 lines up to 2880, with the standard 720p, 1080p, 1440p and 4K among them, at 60 frames a second, drawn on the graphics card, with no 3Dfx card or Glide wrapper.
- **Widescreen**: the 3Dfx (Glide) version shows more of the world at the sides at 16:10, 16:9 or 21:9, nothing stretched; the cockpit, HUD, menus and briefings stay 4:3 in the middle. By default it takes your display's shape.
- **Controller support**: a twin-stick layout for flying, set up and calibrated by the port and yours to change, and the pointer in the menus ([controls](#controller)).
- **3Dfx graphics for the German CD**: the port adds Blue Byte's 3Dfx patch, which today's Windows can't run.
- **No installation**: pick a disc image, the disc's files, an installed game or a repacked game's folder. CD music plays straight from the image.
- **Fullscreen or window**, switched with F11 at any time.
- **Joystick support**: flight sticks, throttles, pedals and the hat, ready to fly with, beside a controller or without one ([controls](#joystick)).
- **Change what the controller and the joystick do**: every function can go on another stick, axis, button or trigger, in the launcher or **in the running game** with the Home key ([how](#changing-the-controls)).
- **A launcher** in the look of the game's menus, which finds and checks your game files.
- **VSync on or off**, in the launcher's Graphics tab or with F9 while you play.
- **Anti-aliasing** (MSAA, 2x to 8x) for smoother edges of the 3Dfx version's 3D, in the launcher's Graphics tab or with F3 while you play.
- **MIDI music on a soundfont or an FM card**: General MIDI, or the game's own AdLib and OPL3 instruments on an emulated sound chip, in the launcher's Sound tab.

## The launcher

![The launcher](release/launcher.png)

The launcher opens before the game. Your choices are saved in `extreme-assault-rust.settings.ini` beside the program (beside the `.AppImage` file on Linux; see *Files kept* under the *Advanced* tab), and `--play` on the command line skips the launcher.

The settings are on tabs along the top: **Main**, **Graphics**, **Sound**, **Controls**, **Hotkeys** and **Advanced**. Change tab with LB and RB on a controller, Q and E, Page Up and Page Down, Ctrl+Tab (with Shift to go back), or a click on the tab. Escape or B goes back to *Main*, and leaves the launcher from there. *Start game* and *Quit* stay at the bottom of every tab. Both keep the settings for the next start.

**Main**

- **Game files** (information only): where your copy of the game is, and which version was found, or what's missing.
- **Choose folder...**: pick a folder in a dialog. You can also drop a folder or disc image onto the window.
- **Choose a disc image or game file**: pick a disc image or any file of the game.
- **Add the 3dfx patch**: only for the German disc without Glide. Pick Blue Byte's German 3Dfx patch, `xa_r110.zip` (from https://www.patches-scrolls.de/patch/1516/7/24201; the port doesn't download it), or drop it onto the window. See *German CD and the 3Dfx patch* below.

**Graphics**

- **3D resolution**: the size the Glide renderer draws the 3D view at, and with it the picture's shape. The first choice, and the default, is *Display*: your display's own size and shape, so a Steam Deck starts at 1280 x 800 (from 4:3 to 21:9; a display wider than 3440 x 1440's shape, such as 32:9, is drawn at that shape with bars at the sides, since a wider 3D view looks like a fisheye). Then every standard size, smallest first:
  - 4:3 (the original): 640 x 480, 800 x 600, 1024 x 768, 1280 x 960, 1600 x 1200, 1920 x 1440, 2048 x 1536, 2880 x 2160, 3840 x 2880.
  - 16:10: 1280 x 800, 1440 x 900, 1680 x 1050, 1920 x 1200, 2560 x 1600.
  - 16:9: 1280 x 720, 1366 x 768, 1600 x 900, 1920 x 1080, 2560 x 1440, 3840 x 2160.
  - 21:9: 2560 x 1080, 3440 x 1440, 5120 x 2160 (the ultrawide displays' own sizes).

  Wider than 4:3 shows more of the world to the left and right, with the same height, nothing stretched. The cockpit, the HUD, the menus and the briefings' frames stay 4:3 in the middle, with the 3D around them (the HUD isn't adjusted to widescreen yet; see *Known limits*). A size of another shape than your display's gets black bars in play; the menus and briefings always fill your display's height, with black at the sides. On the command line, `--aspect=16:9` (or *4:3*, *16:10*, *21:9*, *auto* for the display's) and `--height=1080` pick a size; a height alone is 4:3. Where the processor draws instead of the graphics card, it rounds up to a whole multiple of 640 x 480 (1080 is drawn 1440 high). With the Software renderer the row is greyed out: it draws 640 x 480.
- **Anti-aliasing**: *Off* (the default), *2x*, *4x* or *8x* samples per pixel, which smooth the edges of the Glide renderer's polygons, such as hills against the sky and the edges of buildings and vehicles. Higher costs more of the graphics card's speed and memory; a card that offers fewer uses the most it has. It smooths the edges of polygons only: the edges of see-through parts of textures stay as they are. The same as F3 in the game. Greyed out with the Software renderer, or when the processor draws the 3D.
- **Display**: *Window* or *Fullscreen*.
- **Scaling**: *Fit to screen* (the default) makes the picture as large as the window or screen allows. *Actual size* shows it unscaled, one pixel of the picture for one of the screen, with black around it: pick a *3D resolution* smaller than your screen for it. Needs OpenGL 3.3; without it the picture is always fitted.
- **Renderer**: *Glide* (`XA_3DFX.EXE`, drawn by the port) or *Software* (`XA.EXE`, the game's own renderer). Renderers the chosen copy doesn't have are skipped, such as Glide on the German disc.
- **VSync**: *Off* by default; *On* shows each picture at the screen's refresh, so none is torn. The same as F9 in the game.

**Sound**

- **MIDI music**: what plays the game's MIDI music. *Soundfont* (the default) is a General MIDI synthesizer. *FM (OPL3)* and *FM (AdLib)* are emulated FM sound cards with the game's own instruments, as many players heard it then; OPL3 plays 18 notes at once and AdLib 9, so AdLib drops some notes in full songs. It only counts while *Music* in the game's *Sound Setup* is set to MIDI, not to CD audio. On the command line, `--midi-music=soundfont`, `opl3` or `adlib`.

**Controls**

![The Controls tab](release/launcher-controls.png)

- **Device**: whether the rows below show the *Controller* or the *Joystick*. Each has settings of its own, and both work at once.
- **These settings override the game's own controls.** With a controller or joystick connected, what you set here, or in the same list in the game (Home), replaces what was set in the game's *Adjust Controls* at the next start. You don't need to reset anything in the game.
- **Reset to defaults**: forgets your changes for the device shown.
- **Calibrate joystick**: measures how far your joystick's axes really go, for one that doesn't fly at full speed or moves by itself; see *Calibrating a joystick* below.
- What each axis and button of it does in a mission, one row for each function; the list scrolls with the arrow keys and the mouse wheel. Choose a row and press Enter or A, then move the stick or press the button, trigger or hat it should be on. Escape cancels, and so does waiting five seconds. Hold an axis where you moved it for about half a second, until the row shows it; it doesn't matter which way, right stays right. Left and Right turn an axis round if you want it reversed, and Delete, Backspace or X leaves a function without one. The game has the same list: see *Changing the controls* below.
- The bottom of the tab names the joystick the chosen row is on. A row you haven't changed follows the joysticks that are connected; see *Joystick* below.

**Hotkeys**

- Change the port's own keys (anti-aliasing, VSync, frame counter, fullscreen and the controls window, listed in the order of their keys): choose a row, press the new key or controller button (B or Escape cancels); Delete, Backspace or X turns a hotkey off, and *Reset to defaults* brings back F3, F9, F10, F11 and Home. While a row waits for its key, every key and button is taken for it, so the tab keys can be chosen as hotkeys too.

**Advanced**

- **Only 256-colour modes**, **Only low resolutions** and **Fixed texture memory**: the original's start-up options, described under *Supported versions*. Off by default. The defaults suit most machines; change them if the game runs badly.
- **Skip launcher next time**: *On* starts the game straight away from then on. `--launcher` on the command line, or Shift held while the port starts, brings the launcher back.
- **Files kept** (Linux only): *Beside program* (the default: `extreme-assault-rust.settings.ini`, `extreme-assault-rust.log` and unpacked or copied discs beside the `.AppImage`) or *Home (XDG)* (`~/.config/extreme-assault-rust` for the settings, `~/.local/share/extreme-assault-rust` for the log and the discs, or under `$XDG_CONFIG_HOME` and `$XDG_DATA_HOME`; for AppImage managers that keep all AppImages in one folder). `--xdg` on the command line does the same. The choice is remembered. A change counts at once and saves the settings; files already there aren't moved, and the running program's log stays where it was opened.

When something is wrong with the game files, or unpacking or copying a disc or adding the 3dfx patch fails, the whole message is shown on a page of its own (Up and Down or the wheel scroll a long one); *Start game* shows it again. *Copy to clipboard* on that page (or C, or X on a controller) copies the message with the version number, to paste into a report; on Linux, paste it before closing the launcher unless your desktop keeps a clipboard history.

The launcher works with the mouse, the keyboard (arrow keys to choose and change, Enter to confirm, Escape to go back or quit) and a controller (d-pad to choose and change, A to confirm, Start to start the game, B to go back or quit, LB and RB to change tab). With a joystick, the hat chooses and changes, button 1 confirms and button 2 goes back.

In the game, **F11** switches between fullscreen and a window, and **F10** shows or hides a frame counter. The port starts in fullscreen unless the launcher's Display row says Window. **F9** turns VSync off and on, with a short note saying which: on shows each picture at the screen's refresh, so none is torn, and a frame that comes too late waits for the next refresh; off (the default since 0.7-beta) shows each picture at once, and it can tear (turn it on if you see tearing). The choice is kept for the next start, and `--vsync=off` or `--vsync=on` on the command line sets it too. **F3** steps the anti-aliasing through Off, 2x, 4x and 8x (as far as the graphics card goes), with a short note saying which; the choice is kept as the launcher's *Anti-aliasing* row, and `--msaa=2`, `4` or `8` on the command line sets it too. **Home** opens the list of controls (*Changing the controls* below). **The hotkeys belong to the port**: the game never sees them, so they can't be used for anything in the game; by default they're keys the game doesn't need (up to 0.7-beta they were F6 and F7, which the game uses for its viewing range and ground details). Move or turn them off on the launcher's *Hotkeys* tab if you need those keys.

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

A copy whose programs hold the same code as one of these and differ only elsewhere (such as their texts or build date, as in another language's release) starts too, with a warning in the launcher that it may not work: please report how it goes. Copies with other code are refused, and the log says why: please open an issue with it, so they can be added.

The German disc has no Glide program of its own: the launcher adds the one from Blue Byte's German 3Dfx patch. Other patch levels and other languages' discs aren't supported: their programs differ, and the launcher says which version it found.

- **Glide** is drawn by the port at the resolution you choose (*3D resolution*), on the graphics card through OpenGL 3.3. Without it, or with only a software OpenGL, the processor draws, which is slower at high resolutions; `extreme-assault-rust.log` says which of the two draws.
- **Software** is the game's own renderer, at the game's own resolutions. Choose them in the game: *Options*, *Resolution Setup* lists its low- and high-resolution methods, in 256 colours or HiColor. Three low-resolution ones are greyed out, as the game does with a card that can't show them: *Half-line HiColor* and *HiColor emulated*, whose colours are wrong here, and *HiColor MMX*, which stops the game.
- The original's start-up options are rows on the launcher's *Advanced* tab, though a modern machine doesn't need them: *Only 256-colour modes* (`forbid16bitcolor`, what `LOWCOL.BAT` did), *Only low resolutions* (`forbidhires`, what `LOWMEM.BAT` did) and *Fixed texture memory* (`forbidautoalloc`). They're off by default, as with `START.BAT`. Two options aren't offered: `nonetwork`, because the port has no IPX network to switch off, and `ff` for force-feedback joysticks, which the port doesn't drive.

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

A disc image is unpacked once, into an `extreme-assault-rust-game` folder beside the program (or in `~/.local/share/extreme-assault-rust` with *Files kept* set to *Home (XDG)*), or into one named for the version too (such as `extreme-assault-rust-game-german-cd-1-0-1`) when the first holds something else, so each version keeps its own saves. A `game` folder that an earlier version made keeps being used. The launcher remembers the image and offers the renderers that version has. Keep the image where it is: its CD music plays straight from it. A freshly unpacked disc starts with CD music, and with the controller switched on if one is connected, else with the keyboard; a patched install keeps its own settings, except that its controls get the layout below in the same way, unless it's set to play without a joystick (see *Controller*).

### A repacked game

Some repacks of the game, made to run in DOSBox, keep the installed, patched game (1.23 for Glide, 1.22 for software) in one folder and the CD in another: an `.iso` of the data track, a `.cue` sheet, and an Ogg file for each audio track. The installed game is only a part of the game, so it needs the CD, which a DOSBox repack mounts as a drive. Pick the folder that holds both, such as `HDD/BLUEBYTE/EXTREME` and `CD` side by side, in the launcher. It says "repacked" in the line under *Game files*, and Start does the rest: the `.iso` is unpacked once, as for any disc, with the installed game's files over it, and the CD music plays from the Ogg files, which stay where they are. Saves and settings are in the folder it makes, not in the repack. The CD has to be the English disc (E 1.1.0).

## What works

- The menus, briefings and missions of all six zones, with each supported version.
- The Glide and software renderers.
- Saving and loading, and saves made with the original.
- Sound effects, CD music and MIDI music, on a soundfont or an emulated AdLib or OPL3 card.
- Mouse and keyboard, controllers, and flight sticks with throttles and pedals.
- Changing what the controller and the joystick do, in the launcher and in the running game.

### Keyboard

Without a controller, the game flies on the original's keys, unless you set your own in its *Adjust Controls*:

| Key | Does |
|---|---|
| Up / Down | Forward / back |
| Left / Right | Turn; with Alt, strafe |
| A / Z | Up / down |
| Ctrl | Fire |
| Enter | Rocket |
| Backspace | Change weapon |
| Tab | Select target |

The port looks for a controller or joystick at each start and picks this layout or the controller's. Keys you set yourself in the game's *Adjust Controls* count at every start without a controller; while one is connected the port's list of controls counts (see *Controller*), and your keys come back when you start without it. If you connect one while playing without, restart the port to fly with it. `--controller=on` or `--controller=off` on the command line decides it instead.

### Controller

The controller is ready to fly with: the port sets it up and calibrates it at each start. In missions, until you change it (*Changing the controls* below; the names are the ones in that list):

| Control | Does |
|---|---|
| Left stick | *Forward and back*, and *Strafe* left and right |
| Right stick | *Turn* left and right |
| LT / RT | *Sink* / *Climb* |
| A | *Fire* |
| B | *Select target* |
| X | *Rocket* |
| Y | *Change weapon* |
| LB | *Smart bomb* |
| RB | *Freeze bomb* |
| D-pad | *Look left*, *right*, *up* and *down* (cockpit views); let go to look ahead |
| Start | *Menu (Escape)*: the game's menu, and the question whether to quit |
| Back | *Answer yes* to that question (Y, or J in the German game) |
| Back, held for a second | F12: ends a won mission and goes on to the next. It goes with *Answer yes* if you put that on another button |

These are in the list too, with no button until you give them one: *Strafe left* and *Strafe right* (strafing with two buttons), *Height* (climbing and sinking on one stick axis), *Select target, key 2*, *Radar zoom*, *Look back*, *Outside view*, *Cockpit on and off*, *Displays on and off* and *Next mission (F12)*. All but these first three also have a key on the keyboard, which works beside the controller.

In the menus the controller always does the same, whatever you change: the left stick moves the pointer (the right stick slowly), A clicks, B right-clicks, the D-pad is the arrow keys, Start is Escape and Back answers "yes".

VSync (**F9** on the keyboard), anti-aliasing (**F3**) and the list of controls (**Home**) have no button of their own; give them one on the launcher's *Hotkeys* tab.

**The port's list overrides the game's own controls.** While a controller or joystick is connected, the launcher's *Controls* tab, or the same list in the game (Home), decides what it does. A change in the game's *Adjust Controls* holds only until you quit; after a restart the port's list counts again, with no reset in the game. The same goes for the game's own reset button there.

To fly with your own keys while a controller is connected, choose no joystick under *Joystick type* in the game's *Options*, *Controls Setup*, or start with `--controller=off`. If a controller only works in the menus, that setting is the reason, and a note says so when you press a button.

### Joystick

Flight sticks, throttles and pedals work beside a controller, several at once. How they fly until you change it (*Changing the controls* below) depends on whether there's a throttle, on the stick or on its own:

| Function | With a throttle | Stick only |
|---|---|---|
| Forward and back | Stick forward and back | Stick forward and back |
| Turn | Stick left and right | Stick left and right |
| Height | Throttle: the middle holds the height, forward climbs, back sinks | Hat up and down |
| Strafe | Twist or pedals | Twist or pedals |
| Cockpit views | Hat | Hat left and right |

| Button | Does |
|---|---|
| 1 (the trigger) | Fire |
| 2 | Rocket |
| 3 | Select target |
| 4 | Change weapon |
| 5 | Smart bomb |
| 6 | Freeze bomb |
| 7 | Radar zoom |
| 8 | Outside view |
| 9 | The game's menu (Escape) |
| 10 | Answers "yes" to a question |
| 11 | F12: ends a won mission and goes on to the next |

To strafe with the hat, put *Strafe left* and *Strafe right* on it in the list (*Changing the controls* below). *Look left* and *Look right*, which had it, are then on nothing until you give them a button; the twist still strafes too.

In the menus the stick moves the pointer, button 1 clicks, button 3 right-clicks and the hat is the arrow keys.

An axis counts once it has been moved, so a throttle doesn't climb or sink as the game starts. How far a stick must move before the helicopter does, and how strongly it answers, are the game's own sliders in *Options*, *Controls Setup*.

The list names a joystick's axes by what they usually are, with their number, such as *twist (axis 3)*: the twist grip is what other programs call the z axis or rz. *Strafe* starts on the twist, which doesn't work reliably with every joystick (see *Known limits*). Joysticks differ in how they number their axes, so a name can be wrong; the number is always right. If one does the wrong thing, put the function on the right one, as described next. A joystick that the port takes for a gamepad is listed as *Controller* there, and can be changed just the same.

#### Calibrating a joystick

Many joysticks fly well as they are. Calibrate yours if it doesn't reach full speed at its end or drifts when you let go. It works with any joystick, and measures all that are connected:

1. In the launcher, choose *Calibrate joystick* on the *Controls* tab and press Enter or button 1.
2. Move each axis to both of its ends and hold it there for a second: the stick, the throttle, the pedals. Leave the twist alone (see *Known limits*). The row counts the axes that were moved. Leave one out and it stays as it was.
3. Press Enter or button 1 again, let go of the joystick, and don't touch it for three seconds. The row then says *Done*.

From then on each axis reaches its full value at the ends you showed, and rests where it lay. A worn sensor that jumps is noticed as well: its axis gets a filter and a wider neutral zone, and answers about a tenth of a second later. The result is kept for each model of joystick. Delete on the row takes it back, and Escape stops a calibration.

### Changing the controls

Press **Home** in the game, in a mission or in its menus. The game pauses and shows a list of everything the controller and the joystick can do, the same as the launcher's *Controls* tab:

1. In the first row, Left and Right switch between *Controller* and *Joystick*.
2. Choose a function with the arrow keys, the D-pad, the hat or the mouse, and press Enter, A or the joystick's button 1.
3. Move the stick or press the button, trigger or hat you want for it. If another function had it, that one is left without.
4. Escape, B or Home goes back to the game. The change counts at once and is kept for the next start.

Left and Right turn an axis round, Delete or X leaves a function without a control, and *Reset to defaults*, the second row, brings back those of the device shown. To open the list with a controller button, give *Controls* one on the launcher's *Hotkeys* tab.

**This list overrides the game's own controls**: what you change in the game's *Adjust Controls* with a controller or joystick connected holds until you quit, and after a restart this list counts again. The one exception is *Joystick type* set to no joystick in the game (see *Controller*).

Your changes count in missions. In the menus the controller always works as the *Controller* section says, so you can't lock yourself out. The game's own *Adjust Controls* screen only knows the four axes and four buttons of its time; you don't need it.

## Known limits

- On a controller, some functions, such as radar zoom and the outside view, have no button until you give them one (see *Controller*).
- Joystick support is new: with some sticks you may have to calibrate them (see *Calibrating a joystick*) or set the axes by hand (see *Changing the controls*).
- **A joystick's twist (turning its handle) doesn't work reliably.** With some joysticks a row of the controls list doesn't take it, or the helicopter slides or turns by itself, above all after calibrating. If so, choose *Strafe* (and any other function that's on the twist) and press Delete, and strafe with the hat or two buttons through *Strafe left* and *Strafe right*.
- Each function takes one axis or button, not two buttons together.
- The camera and zoom keys of the outside view stay on the keyboard.
- A patched install picked on its own can't use a disc image as its CD, only one in a repacked game's folder (see *A repacked game*).
- No network play or force feedback.
- No MT-32 music.
- In widescreen the HUD isn't adjusted yet: it stays as at 4:3, in the middle of the picture, away from the screen's edges. We may change that in the future.
- The Software renderer's picture is 4:3.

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

The launcher's text is drawn in two bitmap fonts that are built into the program: Unscii-16 by Viznut (https://github.com/viznut/unscii, public domain; see `host/assets/Unscii-LICENSE.txt`) and Spleen by Frederic Cambus (https://github.com/fcambus/spleen, BSD 2-Clause; its licence is in `host/assets/Spleen-LICENSE.txt`).

The code in `programs/` is translated from the program files of the original game, including the Watcom C runtime they come with. That code belongs to its rights holders, so no licence is granted for it here. This project isn't affiliated with or endorsed by them. Please buy the game.

Generated for `extreme-assault` by the recompiler in `recompiler/`.
