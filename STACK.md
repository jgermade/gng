# STACK.md

Project-specific rules. The generic ones are in [`AGENTS.md`](./AGENTS.md).

## What this is

A port of *Ghouls'n Ghosts* with a new engine that uses the assets of the original ROM set,
supplied by the player. Rust compiled to WebAssembly, plus a thin layer of plain JavaScript
without bundler or npm dependencies. The same engine is also a program for Linux and macOS.

## Layout

| Path | Contents |
| --- | --- |
| `crates/gng-rom` | Reads the ROM set: ZIP, graphics, palettes, maps, animations |
| `crates/gng-core` | Game rules: physics, Arthur, enemies, boss, stages. Deterministic, no I/O |
| `crates/gng-render` | Software renderer, 384x224 |
| `crates/gng-audio` | Music sequencer and YM2151 synthesizer, and which sound each event has |
| `crates/gng-web` | C-ABI exports for JavaScript. Only crate that knows about the browser |
| `crates/gng-desktop` | The program `gng` for Linux and macOS, with SDL3: window, sound, gamepads, menu and saved games |
| `web/` | Page, input, ROM storage and audio thread |
| `engine/` | The page as an engine for launchers: contract, app, and a copy of `engine-specs.js` |
| `tools/` | Build script, browser test and number of the next version |
| `.github/workflows/` | `build.yml` and `release.yml`, see Releases |

`gng-core` never depends on the renderer, audio or web crates; it reports what should be heard
through `Game::events`.

## Verification commands

The version of Rust is fixed in `rust-toolchain.toml`, so that lints are the same in GitHub. Change it on purpose, and fix
what the new one says.

All must pass. `GNG_ROM` is the path of the ROM set ZIP; **tests that need it are skipped, and
reported as passed, when it is not set**, so say which way they were run.

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets -- -D warnings
```

```bash
GNG_ROM=/path/to/set.zip cargo test
```

```bash
tools/build.sh
```

```bash
GNG_ROM=/path/to/set.zip node tools/browser-test.cjs
```

```bash
tools/build-engine.sh
```

```bash
GNG_ROM=/path/to/set.zip node tools/engine-test.cjs
```

The browser tests need Playwright with Chromium. The desktop program compiles SDL3, which needs CMake and some headers:
`tools/install-sdl.sh` installs them on Debian and Ubuntu.

## Development tools

- `cargo run --release -p gng-render --example play -- <zip> <script> <prefix>` plays a script
  and saves screenshots.
- `cargo run --release -p gng-audio --example sound -- <zip> s1 5000 out.wav` renders a song
  (`s<n>`) or an effect (`e<n>`).

- `tools/build-desktop.sh linux-x86_64` makes the package of the desktop program in `packages/`.

## The desktop program

`gng [--data FOLDER] [--lang en|es] [ROM.zip]`. All that it writes goes to the folder: `settings.txt`, `ranking` and
`saves/`. Launchers give it one, and can write `fullscreen=1` in a new `settings.txt`. Without `--data` it is the usual one
of the system. Its texts are in Rust, in both languages where they are used.

## Texts of the page

Written in English as `t('…')`, and translated in `web/i18n.js`. The browser test fails if one is missing there.

## Releases

- `build.yml` runs for every commit to `main`: format, lints, tests, build and browser test. It keeps `dist/` as an
  artifact. **There is no ROM set there, so the tests that need it are skipped**: run them before merging.
- `release.yml` is run by hand, from `main`, and asks which part of the version to increase. It runs `build.yml`, creates
  the tag and the release with the build as a ZIP, the engine for launchers as `gng.tar.gz` and the desktop packages
  `gng-linux-x86_64.tar.gz` and `gng-macos-arm64.tar.gz`, and publishes the page in GitHub Pages.
- The tags are the versions. The `version` of `Cargo.toml` is not used.
- Pages must be set once to be published from GitHub Actions (Settings, Pages, Source).

## Boundaries

- **Never commit, publish or host the ROM set or anything extracted from it** (images, sounds,
  maps, dumps of tables). Addresses, formats and checksums are fine.
- The ROM never leaves the player's browser. It is kept there in the private file system of the site (OPFS), or in
  IndexedDB where a page cannot write files.
- Do not copy code from emulators or disassembled code from the ROM. Observe, describe, and
  write new code.
- Allowed dependencies: `miniz_oxide`; only in `gng-desktop`, `sdl3` (which compiles SDL and leaves it inside) and
  `fontdue` with the Inter typeface, whose licenses go in its package; and `engine/engine-specs.js`, a copy of `@wasm-gaming/engine-specs` that only
  `engine/` uses. Ask before adding any other.
- `unsafe` only in `gng-web`, for the exports.

## Git

- Work on a branch, never directly on the default one. Open pull requests only when asked.
- Small commits, imperative titles, each one passing the verification commands.
