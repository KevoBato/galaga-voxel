# Contributing

Good contributions include reproducible bug reports, small fixes and clearer code.

## Build and check

Install stable Rust and a C compiler. On Debian/Ubuntu, the window dependency also needs
`libx11-dev`, `libxkbcommon-dev`, `libxi-dev` and `libxcursor-dev`.

```sh
cargo test --locked --all-targets
```

These tests need no arcade ROMs. With your own `galaga.zip` in `roms/`, this also plays the game and
compares 12,000 frames of memory, picture and sound with a known-good run:

```sh
cargo test --locked --release --all-targets -- --include-ignored
```

## Make a focused change

Explain what happened, what you expected, and the controls that reproduce it. Mention the operating
system. For a fix, describe the behavior changed and how you checked it.

`core/sim`, `core/emu` and `core/gfx` are unmodified files from
[monkeyx-net/galaga](https://github.com/monkeyx-net/galaga); game-logic fixes belong there first.

Keep ROM archives, extracted chips, and graphics or audio dumps out of contributions.
