# STACK.md

Project-specific rules. The generic ones are in [`AGENTS.md`](./AGENTS.md).

## What this is

A port of *Ghouls'n Ghosts* with a new engine that uses the assets of the original ROM set,
supplied by the player. Rust compiled to WebAssembly, plus a thin layer of plain JavaScript
without bundler or npm dependencies.

## Layout

| Path | Contents |
| --- | --- |
| `crates/gng-rom` | Reads the ROM set: ZIP, graphics, palettes, maps, animations |
| `crates/gng-core` | Game rules: physics, Arthur, enemies, boss, stages. Deterministic, no I/O |
| `crates/gng-render` | Software renderer, 384x224 |
| `crates/gng-audio` | Music sequencer and YM2151 synthesizer |
| `crates/gng-web` | C-ABI exports for JavaScript. Only crate that knows about the browser |
| `web/` | Page, input, ROM storage and audio thread |
| `tools/` | Build script and browser test |

`gng-core` never depends on the renderer, audio or web crates; it reports what should be heard
through `Game::events`.

## Verification commands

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

The browser test needs Playwright with Chromium.

## Development tools

- `cargo run --release -p gng-render --example play -- <zip> <script> <prefix>` plays a script
  and saves screenshots.
- `cargo run --release -p gng-audio --example sound -- <zip> s1 5000 out.wav` renders a song
  (`s<n>`) or an effect (`e<n>`).

## Boundaries

- **Never commit, publish or host the ROM set or anything extracted from it** (images, sounds,
  maps, dumps of tables). Addresses, formats and checksums are fine.
- The ROM never leaves the player's browser.
- Do not copy code from emulators or disassembled code from the ROM. Observe, describe, and
  write new code.
- Allowed dependency: `miniz_oxide`. Ask before adding any other.
- `unsafe` only in `gng-web`, for the exports.

## Git

- Work on a branch, never directly on the default one. Open pull requests only when asked.
- Small commits, imperative titles, each one passing the verification commands.
