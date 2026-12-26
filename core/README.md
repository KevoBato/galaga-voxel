# The game core

`sim/`, `emu/`, `gfx/` and `assets/rom.h` are unmodified files from
[monkeyx-net/galaga](https://github.com/monkeyx-net/galaga) at commit
f5d8e1a38eccf807139164ed810f9b733a682d49, Copyright 2026 monkeyx-net,
under the Apache License 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)).

`glue.c`, `glue.h` and `compat.h` are this project's own: a small interface for Rust, and
what Microsoft's compiler lacks.
