# RFL · Alpha 02 RC1

RFL is an experimental tactical action game combining squad combat, procedural levels, exploration and survival. The game includes a procedural run and two authored missions, The Compound and The Gate. Multiplayer is experimental and may contain lag and synchronization bugs.

[Game page](https://rfl.fi/game/) · [Iris Games listing](https://games.iris.to/npub1cljl4gszy56csyvpgq0t9rvvmtrkspcrxu0kszwwe3t2rqgw9xhqfrqj6v/rfl) · [Play Alpha 01](https://games.iris.to/npub1cljl4gszy56csyvpgq0t9rvvmtrkspcrxu0kszwwe3t2rqgw9xhqfrqj6v/rfl/play)

![A squad advancing through a wooded part of The Compound](docs/compound.png)

## Build

Use the Rust 1.100.1 toolchain in rust-toolchain.toml with the wasm32-unknown-unknown target. Bash runs the build script. The game has no Cargo crate dependencies.

```sh
bash scripts/build.sh
rustc src/game.rs --edition 2021 --test -O -o /tmp/rfl-alpha-tests
/tmp/rfl-alpha-tests
bash scripts/check.sh
```

The check script also needs Python 3 and wasm-tools. Node.js runs scripts/input.mjs and scripts/perf.mjs. The build writes stage/game.wasm. The two-file Iris runtime is stage/game.json and stage/game.wasm. Run `sh scripts/preview.sh` after the build, then serve `target/preview` on a local HTTP server.

This branch contains **0.104.0** for review. Mobile support is experimental. The public play link still opens Alpha 01. See [release notes](RELEASE.md) for the artifact hash.

## Feedback

In co-op, close the Iris multiplayer panel after your guest connects, then select a mode. Include the version, device, game mode and reproduction steps when reporting a problem. See [Contributing](CONTRIBUTING.md).

## Rights

See [rights and attribution](RIGHTS.md) for the source, artwork and branding terms.
