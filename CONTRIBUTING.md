# Contributing

Good contributions include reproducible bug reports, small fixes and clearer code.

## Build and check

Install stable Rust. On Debian/Ubuntu, the window dependency also needs
`libx11-dev`, `libxkbcommon-dev`, `libxi-dev` and `libxcursor-dev`.

```sh
cargo test --locked --all-targets
```

These tests need no arcade ROMs. With your own `galaga.zip` in `roms/`, this also plays the game:

```sh
cargo test --locked --release --all-targets -- --include-ignored
```

After a change to the game's rules, also play it side by side with the arcade's program. Made-up
players play long games on both, and every tick's memory and sound registers have to match, and
every eleventh picture. This needs a C compiler:

```sh
cargo test --locked --release --features check --test native -- --include-ignored
```

`SEED`, `COUNT` and `TICKS` choose other games. The few places where the game differs on purpose are
in `src/native/compare.rs` and `tests/native.rs`.

## Make a focused change

Explain what happened, what you expected, and the controls that reproduce it. Mention the operating
system. For a fix, describe the behavior changed and how you checked it.

`core/sim`, `core/emu` and `core/gfx` are unmodified files from
[monkeyx-net/galaga](https://github.com/monkeyx-net/galaga); the game itself is in `src/native`.

Keep ROM archives, extracted chips, and graphics or audio dumps out of contributions.
