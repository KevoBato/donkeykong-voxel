# Contributing

Good contributions include reproducible bug reports, small fixes and clearer code.

## Build and check

Install stable Rust. On Debian/Ubuntu, the window dependency also needs
`libx11-dev`, `libxkbcommon-dev`, `libxi-dev` and `libxcursor-dev`.

```sh
cargo test --locked --all-targets
```

These tests need no arcade ROMs. With your own `dkong.zip` in `roms/`, this also plays the game:

```sh
cargo test --locked --release --all-targets -- --include-ignored
```

After a change to the game's rules, also play it side by side with the arcade's program. This needs a C
compiler and Python:

```sh
python -I tools/recompile.py
cargo test --locked --release --features check -- --include-ignored
```

Made-up players play both, and what they keep is compared after each tick, and the picture pixel by pixel. The
tunes are compared beat by beat. The noises of walking, jumping and stomping are only close, and
`tests/noises.rs` prints how loud both are. Only this build has the arcade machine in it (`core/`,
`src/original.rs`).

`--shots FOLDER WIDTH HEIGHT LEVEL TICK...` saves pictures of the 3D views without opening a window, and
`--log FILE` writes down what the controller and the game do. Both are described in `src/main.rs`.

## Make a focused change

Explain what happened, what you expected, and the controls that reproduce it. Mention the operating
system. For a fix, describe the behavior changed and how you checked it.

Keep ROM archives, `core/gen` (it is made from the ROM), finished iPhone apps, and graphics or audio dumps out of
contributions. Git ignores them.
