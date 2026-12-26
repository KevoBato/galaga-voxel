# Galaga Voxel

*An unofficial fan project, not affiliated with or endorsed by Bandai Namco.*

Galaga (1981) on Windows and Linux, from your own `galaga.zip`. It has the classic arcade view,
a voxel view with every ship a solid model in a 3D starfield, and first and third person views.

No ROM data is included. You need the MAME set `galaga` (Namco rev. B). Put `galaga.zip` beside the
program or in a `roms` folder there, or choose it when the game asks.

On Linux the AppImage also looks in `~/.local/share/galaga-voxel` (where settings and scores are kept) and in
Batocera's `roms/mame`. For Batocera's Ports, see [`linux/batocera`](linux/batocera).

## Controls

| Action | Keyboard | Controller |
| :--- | :--- | :--- |
| Move | Left / Right or A / D | D-pad or left stick |
| Fire | Space, Z or Left Ctrl | A, X or right trigger |
| Start | 1 or 2 (after a coin) | Start (puts the coin in for you) |
| Coin | 5 or C | |
| Menu, which pauses the game | Esc | Back, or Start in a game |
| View | F1 classic, F3 voxel, F4 first person, F6 third person | LB / RB |
| Radar, in first and third person | M | Y |
| Full screen | F11 | |

**New Game** in the menu also puts the coins in. Lives and difficulty change with the next game, because
the arcade machine reads them when it is switched on. Settings and high scores are kept beside the program.

The 3D views need a graphics card with OpenGL 3.3. The ships and enemies are detailed models of this project's own, in the colours of your ROM; the rest is made
from its pictures. `--models FILE` saves a picture of every model from several sides.

## Building

`cargo build --release` needs Rust and a C compiler (Visual Studio Build Tools on Windows).

On Linux, `linux/build.sh` makes the AppImage; run it on Ubuntu 22.04 so it starts on older systems too.

For iPhones, `ios/build.sh` makes an unsigned IPA for sideloading, on a Mac with Xcode; the "iPhone app" workflow does
it on GitHub. The app asks for your `galaga.zip`, or finds it in its folder in the Files app. Drag on the left half of
the screen to move and tap the right half to fire, or connect a controller.

`cargo test --release` needs no ROMs. With `roms/galaga.zip` in place,
`cargo test --release -- --include-ignored` also plays the game and compares 12,000 frames of memory,
picture and sound with a known-good run.

## Licence

This project's own code is under the [MIT License](LICENSE); parts come from
[digdug-voxel](https://github.com/KevoBato/digdug-voxel). The game core in [`core/`](core) is from
[monkeyx-net/galaga](https://github.com/monkeyx-net/galaga), under the
[Apache License 2.0](core/LICENSE).
