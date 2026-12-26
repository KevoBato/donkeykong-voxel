# Donkey Kong Voxel

*An unofficial fan project, not affiliated with or endorsed by Nintendo. Made with the help of AI.*

The 1981 arcade game on Windows, from your own `dkong.zip` (the MAME set `dkong`, US set 1). So far it has the
classic view only; the 3D views come next. **Local project: not published.**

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
| Full screen | F11 | |

## Tests

`cargo test --release -- --include-ignored` needs the ROM and `core/gen`. One test plays six games of 20,000 ticks and
compares the recompiled program with the interpreter after every block: registers, time and memory. The picture, sound
and board code is shared by both, so that test doesn't check it.

## Where it comes from

See [core/README.md](core/README.md). The window, menu, controller and sound code is from Galaga Voxel.
