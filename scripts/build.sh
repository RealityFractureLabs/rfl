#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
rustc src/game.rs --edition 2021 --crate-type cdylib --target wasm32-unknown-unknown \
  -C opt-level=s -C lto=fat -C codegen-units=1 -C strip=symbols -C link-arg=--max-memory=33554432 -C link-arg=-zstack-size=2097152 \
  -o stage/game.wasm
chmod 644 stage/game.wasm
