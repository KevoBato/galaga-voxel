# The arcade program in C

The game in `src/native` doesn't use this. It is compiled only with `--features check`, to compare the
two (see [CONTRIBUTING.md](../CONTRIBUTING.md)).

`sim/`, `emu/`, `gfx/` and `assets/rom.h` are files from
[monkeyx-net/galaga](https://github.com/monkeyx-net/galaga) at commit
f5d8e1a38eccf807139164ed810f9b733a682d49, Copyright 2026 monkeyx-net,
under the Apache License 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)).

They are unmodified except `sim/sim.c` and `sim/sim.h`: the read line from the
06xx to the 51xx now changes only on the 06xx's clock. Before, the 51xx could take the
last byte of a command for a read, and the game then showed button presses as
credits after a game over.

`glue.c`, `glue.h` and `compat.h` are this project's own: a small interface for Rust, and
what Microsoft's compiler lacks.
