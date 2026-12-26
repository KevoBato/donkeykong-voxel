# Donkey Kong Voxel

*An unofficial fan project, not affiliated with or endorsed by Nintendo. Made with the help of AI.*

The 1981 arcade game on Windows and Linux, from your own `dkong.zip` (the MAME set `dkong`, US set 1). It has four
views: the classic picture, the whole level in voxels, third person and first person. The arcade program runs the game
in all of them. **Local project: not published.**

## Build and play

Put `dkong.zip` in `roms/`, then:

```sh
python -I tools/recompile.py   # optional: turns the ROM's program into C, in core/gen
cargo run --release
```

Without `core/gen`, or with `DK_NO_RECOMPILED=1` set when building, the game runs the ROM's program in its own
interpreter (`src/z80.rs`) and plays the same. **`core/gen` is made from Nintendo's program: never publish it, or a
program built with it.** Git ignores it, as it does the ROM and the screenshots.

| Action | Keyboard | Controller |
| :--- | :--- | :--- |
| Move and climb | Arrows or WASD | D-pad or left stick |
| Jump | Space, Z or Left Ctrl | A, X or right trigger |
| Start | 1 or 2, after a coin (5) | Start, which puts the coin in for you |
| Menu, which pauses | Esc | Back, or Start in a game |
| Classic, voxel, first person, third person | F1, F3, F4, F6 | LB and RB step through them |
| Map in the corner | M | Y |
| Full screen | F11 | |

In first person, up walks ahead (or climbs up), down turns round and walks (or climbs down), and left or right takes a
ladder on that side. The other views use the arcade's own directions.

## Linux and Batocera

`linux/build.sh` builds an AppImage in Ubuntu 22.04. With `core/gen` there it has code made from the ROM in it, so that
one is for your own machines only. On Batocera it goes in `/userdata/system/add-ons/donkeykong-voxel`, and the two files
in `linux/batocera` go in `roms/ports`. It uses `dkong.zip` from `roms/mame` or `roms/fbneo`. Hotkey and Start close it.

## Tests

`cargo test --release -- --include-ignored` needs the ROM and `core/gen`. One test plays six games of 20,000 ticks and
compares the recompiled program with the interpreter after every block: registers, time and memory. The picture, sound
and board code is shared by both, so that test doesn't check it.

`--shots FOLDER WIDTH HEIGHT LEVEL TICK...` saves pictures of the 3D views without opening a window, and `--log FILE`
writes down what the controller and the game do. Both are described in `src/main.rs`.

## Where it comes from

See [core/README.md](core/README.md). The window, menu, controller and sound code is from Galaga Voxel.
