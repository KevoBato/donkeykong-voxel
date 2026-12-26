<h1 align="center">
  <img src="docs/logo.png" alt="Donkey Kong Voxel, in slanted voxel letters" width="760" />
</h1>

<p align="center"><em>An unofficial fan project, not affiliated with or endorsed by Nintendo.</em></p>

<p align="center"><strong>This project is made with the help of AI.</strong></p>

The 1981 arcade game in 3D on Windows, Linux and iPhone: see the whole level in voxels, play in first or third person,
or play it the original way. Bring your own `dkong.zip`.

- **Four views:** classic, voxel, first person and third person
- **Controllers** on Windows, Linux and iPhone, and touch controls on iPhone
- **In-game menu** for the view, volume, lives and more
- **Native code:** the game is written in Rust, with no emulator in it

---

## Quick start

Download the game from the [latest release](https://github.com/KevoBato/donkeykong-voxel/releases/latest). You also need your own `dkong.zip` (the MAME set
`dkong`, US set 1).

- **Windows:** put `donkeykong-windows-x86_64.exe` in a folder of its own, start it, and choose your `dkong.zip` when it
  asks. It only asks once.
- **Linux and Batocera:** see [Linux](#linux).
- **iPhone:** see [iPhone](#iphone).

Press **`Esc`**, or **Back** on a controller, for the menu, and choose **NEW GAME**. It puts the coins in
for you.

---

## Controls

| Action | Keyboard | Controller |
| :--- | :--- | :--- |
| Move and climb | **`Arrow Keys`** or **`WASD`** | D-pad or left stick |
| Jump | **`Space`**, **`Z`** or **`Left Ctrl`** | A, X or right trigger |
| Start | **`1`** or **`2`** players, after a coin | Start, which puts the coin in for you |
| Insert a coin | **`5`** or **`C`** | |
| Menu, which pauses the game | **`Esc`** | Back, or Start in a game |
| Change the view | **`F1`** classic, **`F3`** voxel, **`F4`** first person, **`F6`** third person | LB / RB |
| Map in the corner | **`M`** | Y |
| Full screen | **`F11`** | |

Buttons are named as on an Xbox controller; PlayStation, Nintendo and other controllers use the ones in
the same places.

In first person, up walks ahead or climbs up, down turns round and walks or climbs down, and left or right takes a
ladder on that side. The other views use the arcade's own directions.

Lives and the bonus score change with the next new game.

### Command-line options

| Option | Effect |
| :--- | :--- |
| `--classic`, `--voxel`, `--first`, `--third` | Start in that view |
| `--fullscreen` | Start in full screen |

---

## ROM setup

> **Note:** No ROM data is included in this repository. You must supply your own legally obtained
> **Donkey Kong (US set 1)** arcade ROM set.

Put `dkong.zip` beside the program or in a `roms` folder there, or on Windows choose it when the game asks. Its files
are recognized by their contents, so their names don't matter.

---

## Linux

The release has `donkeykong-linux-x86_64.AppImage`, for 64-bit Intel and AMD computers with X11 or
Wayland (through Xwayland) and glibc 2.35 or later. It uses a `dkong.zip` in its own folder or a `roms` folder there. If
your system has no FUSE, add `--appimage-extract-and-run`.

### Batocera

1. Have `dkong.zip` in the `mame` or `fbneo` ROM folder. The game finds it there.
2. Put the AppImage in `/userdata/system/add-ons/donkeykong-voxel/` and make it executable.
3. Put both files from [`linux/batocera`](linux/batocera) in `/userdata/roms/ports/`, and make the `.sh` one
   executable.
4. Choose **Main Menu > Game Settings > Update Gamelists**, then start it from **Ports**.

**Hotkey + Start** closes the game. Its messages go to `/userdata/system/logs/donkeykong-voxel.log`.

---

## iPhone

The app needs iOS 15 or later. Install `donkeykong-iphone.ipa` from the release with a sideloading app such as iloader,
and choose your `dkong.zip` when it first starts.

| Touch | Action |
| :--- | :--- |
| Touch the right side | Start a game, then jump |
| Drag on the left side | Move and climb |
| **MENU** | Open the menu, which pauses the game; tap a line to choose or change it |
| **VIEW** | Next view |

The on-screen buttons hide while you use a controller.

---

## How it works

The game is in [`src/native`](src/native). Nothing in it stands in for the arcade machine; there is no processor, memory
map or sound chip. From the ROM set it takes only what is looked at or listened to: pictures, colours, level layouts,
paths, words, notes and recorded growls. Two things are left out: sprites that vanish when more than 16 share a column,
and the arcade board's short stalls when it is busy.

---

## Building

`cargo build --locked --release` needs only Rust. The 3D views need a graphics card with OpenGL 3.3.

- **Linux:** on Ubuntu 22.04, or in its container, run `sudo linux/build.sh packages` once and then `linux/build.sh`.
  It makes `target/linux/donkeykong-linux-x86_64.AppImage`.
- **iPhone:** `bash ios/build.sh` on a Mac makes `target/ios/DonkeyKong-empty.ipa`; the "iPhone app" workflow builds the
  same file on GitHub. `python -I ios/finish.py ipa/DonkeyKong-empty.ipa ipa/DonkeyKong.ipa` can add your own ROM set to
  it; never share that one.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the tests.

| File | Description |
| :--- | :--- |
| [`src/main.rs`](src/main.rs) | Window, keyboard and controller input, and the game's main loop |
| [`src/native/`](src/native) | The game's rules, its flat picture, tunes and sounds |
| [`src/game.rs`](src/game.rs) | What the rest of the program sees of the game |
| [`src/scene.rs`](src/scene.rs) | What the 3D views show, and their cameras |
| [`src/sculpt.rs`](src/sculpt.rs), [`src/voxel.rs`](src/voxel.rs) | Voxel models |
| [`src/gpu.rs`](src/gpu.rs) | Drawing on the graphics card |
| [`src/menu.rs`](src/menu.rs) | In-game menu for keyboard, controller and touch |
| [`src/linux.rs`](src/linux.rs), [`src/sdl.rs`](src/sdl.rs), [`linux/`](linux) | Linux graphics, full screen, sound and controllers, and the AppImage |
| [`src/mobile.rs`](src/mobile.rs), [`src/ios.rs`](src/ios.rs), [`ios/`](ios) | iPhone app |
| [`core/`](core), [`src/original.rs`](src/original.rs) | The original machine, for the comparison tests only |

---

## Credits and license

This project's own code is under the [MIT License](LICENSE).

**In the game:**

- [galaga-voxel](https://github.com/KevoBato/galaga-voxel), by the same author: much of the window, graphics, menu,
  controller and iPhone code
- [minifb](https://github.com/emoon/rust_minifb), [windows-sys](https://github.com/microsoft/windows-rs) and
  [x11-dl](https://github.com/AltF02/x11-rs): the window, and access to Windows and Linux
- [SDL2](https://github.com/libsdl-org/SDL), in the Linux AppImage: sound and controllers

**For testing only.** An early version ran on this code. The game has since been rewritten in Rust, and the code is kept
to check it against the arcade original. It is not in the downloads:

- [olopeich/8-bit-arcade](https://github.com/olopeich/8-bit-arcade), under the BSD 3-Clause licence: the arcade machine in
  [`core/`](core) ([licence](core/LICENSE)) and the recompiler in [`tools/`](tools) ([licence](tools/LICENSE)), with
  changes and additions listed in [`core/README.md`](core/README.md)
- [Suspence00/digdug-decomp](https://github.com/Suspence00/digdug-decomp), under the MIT License: the Z80 interpreter in
  [`src/z80.rs`](src/z80.rs), with changes

**Reference:** [furrykef/dkdasm](https://github.com/furrykef/dkdasm), for what the original game keeps where in its memory.
