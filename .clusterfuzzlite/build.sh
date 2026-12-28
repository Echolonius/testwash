#!/bin/bash -eu

cd "$SRC/testwash"
cargo fuzz build -O
cp fuzz/target/x86_64-unknown-linux-gnu/release/parse_unified_diff "$OUT/"
