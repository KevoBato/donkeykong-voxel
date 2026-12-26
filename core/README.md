# The game core

Only for tests: the original machine the game is checked against. No build that is played has it in.

The board (`hw`), picture (`video`), sound (`i8035`, `discrete`, `audio`) and processor helpers (`cpurt`) are from
[olopeich/8-bit-arcade](https://github.com/olopeich/8-bit-arcade), commit `4e047f0462c13700becef7fe65857f073aa11495`,
under the BSD 3-Clause licence in `LICENSE`. So are the recompiler in `tools/recomp` and `tools/dkong_entries.txt`.

Changed here: ROMs come from memory instead of files, Windows sound output, save states and log files are gone, and
sound is made at 48 kHz. `glue` is new, and so is the sound program's recompiler, `tools/recompile_sound.py`,
whose instructions (`i8035_ops.h`) are the emulator's.

`gen/` is made by `tools/recompile.py` from the player's ROM, and stays out of Git.

`src/z80.rs` is the reference interpreter of
[Suspence00/digdug-decomp](https://github.com/Suspence00/digdug-decomp) (MIT), with cycle counts added. Only the `check` build has it, for tests.
