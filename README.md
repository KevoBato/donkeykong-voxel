# Donkey Kong Voxel

*An unofficial fan project, not affiliated with or endorsed by Nintendo. Made with the help of AI.*

The 1981 arcade game on Windows, Linux and iPhone, from your own `dkong.zip` (the MAME set `dkong`, US set 1). It has four
views: the classic picture, the whole level in voxels, third person and first person. The arcade program runs the game
in all of them. **Not published.**

## Build and play

Put `dkong.zip` in `roms/`, then:

```sh
python -I tools/recompile.py   # turns the ROM's two programs into C, in core/gen
cargo run --release
```

Both of the arcade's programs, the game's and the sound processor's, are recompiled: turned into C ahead of time and
built into the game. There is no emulated processor in it. The board around them (picture, sound circuits, memory
transfers) is written in C. **`core/gen` is made from Nintendo's programs: never publish it, or a program built with
it.** Git ignores it, as it does the ROM and the screenshots. Without it the project builds, but has no game to play.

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

`linux/build.sh` builds an AppImage in Ubuntu 22.04. It has code made from the ROM in it, so that
one is for your own machines only. On Batocera it goes in `/userdata/system/add-ons/donkeykong-voxel`, and the two files
in `linux/batocera` go in `roms/ports`. It uses `dkong.zip` from `roms/mame` or `roms/fbneo`. Hotkey and Start close it.

## iPhone

A Mac must build an iPhone app, so GitHub does, from code without anything of the ROM's in it. This computer then adds
the game: the core is a framework of its own, which needs only LLVM (`clang` and `ld64.lld`) to build.

```sh
gh workflow run "iPhone app"            # then download DonkeyKong-empty.ipa into ipa/
python -I ios/finish.py ipa/DonkeyKong-empty.ipa ipa/DonkeyKong.ipa
```

Install `ipa/DonkeyKong.ipa` with a sideloading app such as iloader. It has the ROM in it: for your own devices only.
Drag on the left to move and touch the right to jump, or use a controller.

## Tests

`cargo test --release --features check -- --include-ignored` needs the ROM and `core/gen`. Only that build has
interpreters in it, to check the recompiled programs against. One test plays six games of 20,000 ticks and compares
the game's program after every block: registers, time and memory. Another plays twelve and also asks for sounds at
random, comparing every sample and the sound processor's whole state. Each fails if the recompiled program lacks
anything. The picture, sound circuits and board code is shared by both, so these tests don't check it.

`--shots FOLDER WIDTH HEIGHT LEVEL TICK...` saves pictures of the 3D views without opening a window, and `--log FILE`
writes down what the controller and the game do. Both are described in `src/main.rs`.

## Where it comes from

See [core/README.md](core/README.md). The window, menu, controller and sound code is from Galaga Voxel.
