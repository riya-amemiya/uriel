#!/bin/bash -eu

cd "$SRC/uriel"

cargo fuzz build -O --debug-assertions

cp fuzz/target/x86_64-unknown-linux-gnu/release/url "$OUT/"
zip -j "$OUT/url_seed_corpus.zip" fuzz/corpus/url/*
