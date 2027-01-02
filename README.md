# gng

A port of the 1988 arcade game *Ghouls'n Ghosts* to the browser, with a completely new engine
written in Rust and compiled to WebAssembly. Graphics, maps, animations and music are read
from the original ROM set, which **is not included**: the player supplies it, and it is
processed in their browser without being uploaded anywhere.

The whole game can be played, second loop included, up to the ending and its parade of enemies, with ranking and continue. While nobody plays it tells its story and plays by itself, as the original. See [`ROADMAP/`](ROADMAP/) for the plan.

## Build and play

Needs a Rust toolchain with the `wasm32-unknown-unknown` target.

```bash
rustup target add wasm32-unknown-unknown
```

```bash
tools/build.sh
```

```bash
python3 -m http.server -d dist 8000
```

Then open <http://localhost:8000> and choose the ZIP of the ROM set. The keys are shown on the
page, and Escape opens a menu where they can be changed. Phones and tablets have touch controls,
whose size and place can be changed in the same menu, and the game fills the screen while they are
held sideways. iPhones only do that when the page is opened from the home screen.

The menu also has two options that the original does not: a wide screen, on by default, that shows
more of the stage at the sides, and soft edges, that round the steps of the outlines. Its page of mods has one,
off by default, that corrects faults of the original game.

The game is saved by itself while it is played, and the last one is offered the next time the page is
opened. The menu also has five slots to save it at will.

## On the desktop

Releases also have the game as a program for Linux (`gng-linux-x86_64.tar.gz`) and for Macs with Apple silicon
(`gng-macos-arm64.tar.gz`), with the same menu options, in English and Spanish, and saved games of its own. Choose the ZIP of
the ROM set in its menu, drop it on the window, or give it as an argument. To build it, with CMake and, on Debian and Ubuntu, after
`tools/install-sdl.sh`:

```bash
cargo run --release -p gng-desktop -- /path/to/ghouls.zip
```

## Inside of a launcher

Each release also has `gng.tar.gz`: the same game as an engine with the contract of
[`@wasm-gaming/engine-specs`](https://github.com/wasm-gaming/engine-specs), for launchers as
[play.germade](https://github.com/jgermade/play.germade). The launcher supplies the ROM set of the
player, and the saved games go to its folder for the game. To build it, after `tools/build.sh`:

```bash
tools/build-engine.sh
```

## Documentation

- [`STACK.md`](STACK.md) — architecture, commands and rules specific to this project.
- [`AGENTS.md`](AGENTS.md) — generic rules for agents (`CLAUDE.md` symlinks to it).
- [`ROADMAP/`](ROADMAP/) — project plan by date, with Mermaid Gantt diagrams.
- [`RECORD/`](RECORD/) — project memory (`.WIP` append-only, `.completed` read-only).
