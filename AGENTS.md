# Agent guide for this plugin

This repository is a plugin for [Soulshale](https://github.com/hthoene/soulshale), a Minecraft
Java server. Before you change anything, read the guide
[Building plugins with an AI agent](https://github.com/hthoene/soulshale/blob/dev/docs/plugins-agents.md).
It explains owners and threads, where to look up events and functions, and the rules below
with examples.

## This plugin

- Kind: native (Rust), a port of [MiniMOTD](https://github.com/jpenilla/MiniMOTD) (MIT, keep the
  copyright notice in `LICENSE` and the credit in the README)
- Oldest Soulshale release supported: `v0.1.0-beta.39+mc26.4.1` (the SDK is pinned to it in
  `Cargo.toml`; needed for `Player::hidden`)
- Build: `cargo build --release`; `scripts/package.sh` writes the `.soul` package
- Test: `cargo test` for the logic; on a local server with real status pings (also many at
  once), players who may be listed, a hidden player, two icons and soulshale-placeholders
- Licences: after every change of `Cargo.lock` or `rust-toolchain.toml` run
  `scripts/third-party-licenses.py` (Python 3) and commit `THIRD_PARTY_LICENSES`;
  `scripts/package.sh` packs it.

## Layout

| Where | What |
|---|---|
| `src/lib.rs` | Start and registration, nothing else |
| `src/config.rs` | `config.toml` into typed, checked settings with `config-version` |
| `src/logic/` | Rules without calls to the server, unit-tested; knows none of the other parts |
| `src/core.rs` | What the parts share: looks at the server and publishes the next answer |
| `src/events/`, `src/commands/` | The ping and the commands, one file each |
| `src/storage.rs` | The only module that reads files |
| `src/placeholders.rs` | The placeholder API |
| `src/messages.rs` | What the commands say |
| `lang/` | Texts per language; English is always there |

A new feature gets a file of its own.

## Code rules

- Everything in the repository is in English: code, names, comments, logs, docs, commit messages.
  Translations are the only exception.
- Rust edition 2024; `rust-toolchain.toml` and the SDK tag follow the supported Soulshale release.
- At most 400 lines per file and 80 per function, tests not counted.
- Before handing over: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`.
- No `unwrap`, `expect` or `panic` outside tests. Return errors and log them so that they can be
  understood.
- Never block the server: files, databases and the internet belong in the background. Hold no lock
  of your own across a call into the server.
- No dupes: take items or money first, check that it worked, then give.
- Unit tests for all logic, and a run on a test server.
- Dependencies only when really needed, with a fitting licence, a fixed version and `Cargo.lock` in
  the repository.
- Never: credentials in the code, dead code, copied blocks.

## Rules of the platform

- **Look it up, don't guess.** Check every API in the SDK source or `cargo doc --open`; do not
  assume a Paper API exists.
- **Pings come from outside and in great numbers.** The handler reads the published answer and
  nothing else: no files, no calls to the server, no other plugins, no panic (a panic refuses
  the ping, an error sends the server's answer with every player in it).
- **Hidden players** are neither counted nor named. When that cannot be told, nobody is shown.
- **A status answer has at most 32767 characters**; longer ones make the server look offline.
- **Least rights.** Permission nodes with safe defaults; register only `soulmotd.*` nodes.
- **Compatibility.** SemVer for the plugin, a changelog entry per release; keep the SDK pinned to
  the oldest supported Soulshale release.
- **Keep the docs true.** README: commands, permissions, placeholders, supported Soulshale
  versions. `docs/CONFIGURATION.md`: every config key.

## Before a release

Run the checklist in
[Before publishing](https://github.com/hthoene/soulshale/blob/dev/docs/plugins-agents.md#10-before-publishing).
To list the plugin on [soulshale.org/plugins](https://soulshale.org/plugins): public GitHub
repository, topic `soulshale-plugin`, a short description.
