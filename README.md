<h1 align="center">
  <img src="docs/logo.png" alt="Galaga Voxel, with voxel models of a bee, the fighter and a Boss Galaga" width="640" />
</h1>

<p align="center"><em>An unofficial fan project, not affiliated with or endorsed by Bandai Namco.</em></p>

<p align="center"><strong>This project is made with the help of AI.</strong></p>

Play the 1981 arcade classic **Galaga** in 3D on Windows, Linux and iPhone. Fight solid voxel enemies in a 3D
starfield, fly in first or third person, or play it the original way. Bring your own `galaga.zip`.

<p align="center">
  <img src="docs/screenshot_voxel.png" alt="Voxel view: the fighter shooting at the formation" width="460" />
  &nbsp;
  <img src="docs/screenshot_first_person.png" alt="First-person view: a bee diving past the fighter's nose" width="460" />
</p>
<p align="center">
  <img src="docs/screenshot_third_person.png" alt="Third-person view: a Boss Galaga's tractor beam above the fighter" width="460" />
  &nbsp;
  <img src="docs/screenshot_tractor_beam.png" alt="First-person view: looking up into a tractor beam" width="460" />
</p>

- **Four views:** classic, voxel, first person and third person, with detailed voxel ships and enemies
- **Controllers** on Windows, Linux and iPhone, and touch controls on iPhone
- **Remaster view:** on a tall screen, such as a phone held upright, the enemies are higher up and the field is longer; first and third person fill it too
- **In-game menu** for the view, volume, lives, difficulty and more

The game is written in Rust and runs without an emulator. It is checked tick by tick against the arcade's program, using
[monkeyx-net/galaga](https://github.com/monkeyx-net/galaga)'s translation of it to C.

---

## Quick start

You need your own `galaga.zip` (the MAME set `galaga`, Namco rev. B). Downloads are on this repository's Releases page.

- **Windows:** put `galaga-windows-x86_64.exe` in a folder of its own, such as in Documents, and run it.
  Choose your `galaga.zip` when it asks. It only asks once.
- **Linux and Batocera:** see [Linux](#linux).
- **iPhone:** see [iPhone](#iphone).

Press **`Esc`**, or **Back** on a controller, for the menu, and choose **NEW GAME**. It puts the coins in
for you.

---

## Controls

| Action | Keyboard | Controller |
| :--- | :--- | :--- |
| Move | **`Left`** / **`Right`** or **`A`** / **`D`** | D-pad or left stick |
| Fire | **`Space`**, **`Z`** or **`Left Ctrl`** | A, X or right trigger |
| Start | **`1`** or **`2`** players, after a coin | Start, which puts the coin in for you |
| Insert a coin | **`5`** or **`C`** | |
| Menu, which pauses the game | **`Esc`** | Back, or Start in a game |
| Change the view | **`F1`** classic, **`F3`** voxel, **`F4`** first person, **`F6`** third person, **`F7`** remaster | LB / RB |
| Radar, in first and third person | **`M`** | Y |
| Full screen | **`F11`** | |

Buttons are named as on an Xbox controller; PlayStation, Nintendo and other controllers use the ones in
the same places.

Lives and difficulty change with the next game, because the arcade machine reads them when it is switched on.
Settings and high scores are kept beside the program, or on Linux in `~/.local/share/galaga-voxel`.

### Command-line options

| Option | Effect |
| :--- | :--- |
| `--voxel`, `--remaster`, `--first`, `--third` | Start in that view |
| `--fullscreen` | Start in full screen |
| `--models FILE` | Save a picture of every model from several sides |

---

## ROM setup

> **Note:** No copyrighted ROM or PROM data is included in this repository or in the downloads. You must supply
> your own legally obtained **Galaga (Namco rev. B)** arcade ROM set.

Put `galaga.zip` beside the program or in a `roms` folder there, or on Windows choose it when the game asks. Its files
are recognized by their contents, so their names don't matter.

---

## Linux

`galaga-linux-x86_64.AppImage` is for 64-bit Intel and AMD computers with X11 or Wayland (through Xwayland). It needs
glibc 2.35 or later, which Ubuntu 22.04, Debian 12 and current Fedora, Arch and openSUSE have. Make it executable
and run it:

```sh
chmod +x galaga-linux-x86_64.AppImage
./galaga-linux-x86_64.AppImage
```

It uses a `galaga.zip` in its own folder or in `~/.local/share/galaga-voxel`. If your system has no FUSE, add
`--appimage-extract-and-run`.

### Batocera

1. Have `galaga.zip` in the `mame` or `fbneo` ROM folder. The game finds it there.
2. Put the AppImage in `/userdata/system/add-ons/galaga-voxel/` and make it executable.
3. Put both files from [`linux/batocera`](linux/batocera) in `/userdata/roms/ports/`, and make the `.sh` one
   executable.
4. Choose **Main Menu > Game Settings > Update Gamelists**, then start it from **Ports**.

**Hotkey + Start** closes the game. Its messages go to `/userdata/system/logs/galaga-voxel.log`.

---

## iPhone

The app needs iOS 15 or later. `galaga-iphone.ipa` is unsigned, so install it with a sideloading app. It has no ROMs:
it asks for your `galaga.zip` when it first starts, so put that in the Files app beforehand.

| Touch | Action |
| :--- | :--- |
| Touch the right side | Start a game, then fire |
| Drag on the left side | Move |
| **MENU** | Open the menu, which pauses the game; tap a line to choose or change it |
| **VIEW** | Next view |

The on-screen buttons hide while you use a controller.

---

## Building

`cargo build --locked --release` needs only Rust (and on Windows, Visual Studio Build Tools). The 3D views need a graphics
card with OpenGL 3.3.

- **Linux:** on Ubuntu 22.04, or in its container, run `sudo linux/build.sh packages` once and then `linux/build.sh`.
  It makes `target/linux/galaga-linux-x86_64.AppImage`.
- **iPhone:** `bash ios/build.sh` on a Mac makes `target/ios/Galaga.ipa`; the "iPhone app" workflow builds the same
  file on GitHub.

See [CONTRIBUTING.md](CONTRIBUTING.md) for the tests.

| File | Description |
| :--- | :--- |
| [`src/main.rs`](src/main.rs) | Window, keyboard and controller input, and the game's main loop |
| [`src/native/`](src/native) | The game: ship, enemies, scores, demo, tunes and picture |
| [`src/game.rs`](src/game.rs) | What the rest of the program sees of the game |
| [`src/scene.rs`](src/scene.rs) | What the 3D views show, and their cameras |
| [`src/sculpt.rs`](src/sculpt.rs), [`src/voxel.rs`](src/voxel.rs) | Detailed ships and enemies, and models made from the game's pictures |
| [`src/gpu.rs`](src/gpu.rs) | Drawing on the graphics card |
| [`src/menu.rs`](src/menu.rs) | In-game menu for keyboard, controller and touch |
| [`src/linux.rs`](src/linux.rs), [`src/sdl.rs`](src/sdl.rs), [`linux/`](linux) | Linux graphics, full screen, sound and controllers, and the AppImage |
| [`src/mobile.rs`](src/mobile.rs), [`src/ios.rs`](src/ios.rs), [`ios/`](ios) | iPhone app |
| [`core/`](core) | The arcade program in C, only for checking the game against it |

---

## License

This project's own code is under the [MIT License](LICENSE); parts come from
[digdug-voxel](https://github.com/KevoBato/digdug-voxel). The game in `src/native` was
worked out from the arcade's program with the help of the C code in [`core/`](core), which is only built for tests and is from
[monkeyx-net/galaga](https://github.com/monkeyx-net/galaga), under the [Apache License 2.0](core/LICENSE).
