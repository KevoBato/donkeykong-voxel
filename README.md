# Donkey Kong Voxel

*An unofficial fan project, not affiliated with or endorsed by Nintendo. Made with the help of AI.*

The 1981 arcade game on Windows, Linux and iPhone, from your own `dkong.zip` (the MAME set `dkong`, US set 1). It has four
views: the classic picture, the whole level in voxels, third person and first person. The same game runs
in all of them. **Not published.**

## Build and play

Put `dkong.zip` in `roms/`, then:

```sh
cargo run --release
```

The game is a program of its own, written in Rust: `src/native`. Nothing in it stands in for the arcade machine; there
is no processor, memory map or sound chip. From the ROM set it takes only what is looked at or listened to: pictures,
colours, level layouts, paths, words, notes and recorded growls. It behaves as the original does, tick by tick, up to
the broken bonus of level 22 that ends the game. Two things are left out: sprites that vanish when more than 16 share a
column, and the arcade board's short stalls when it is busy.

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

`linux/build.sh` builds an AppImage in Ubuntu 22.04. On Batocera it goes in `/userdata/system/add-ons/donkeykong-voxel`, and the two files
in `linux/batocera` go in `roms/ports`. It uses `dkong.zip` from `roms/mame` or `roms/fbneo`. Hotkey and Start close it.

## iPhone

A Mac must build an iPhone app, so GitHub does, without a ROM set. This computer then adds yours.

```sh
gh workflow run "iPhone app"            # then download DonkeyKong-empty.ipa into ipa/
python -I ios/finish.py ipa/DonkeyKong-empty.ipa ipa/DonkeyKong.ipa
```

Install `ipa/DonkeyKong.ipa` with a sideloading app such as iloader. It has the ROM in it: for your own devices only.
Drag on the left to move and touch the right to jump, or use a controller.

## Tests

`cargo test --release -- --include-ignored` needs the ROM set and plays the game.

`python -I tools/recompile.py` and then `cargo test --release --features check -- --include-ignored` also check it
against the original. Only that build has the arcade machine in it (`core/`, `src/original.rs`): its programs, turned
into C, on a model of its board. Made-up players play both side by side, and everything they keep is compared after each
tick, and the picture pixel by pixel; the tunes are compared beat by beat. The noises of walking, jumping and stomping
are only close, and `tests/noises.rs` prints how loud both are. **`core/gen` is made from Nintendo's programs: never
publish it.** Git ignores it, as it does the ROM and the screenshots.

`--shots FOLDER WIDTH HEIGHT LEVEL TICK...` saves pictures of the 3D views without opening a window, and `--log FILE`
writes down what the controller and the game do. Both are described in `src/main.rs`.

## Where it comes from

See [core/README.md](core/README.md). The window, menu, controller and sound code is from Galaga Voxel.
