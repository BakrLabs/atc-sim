#!/bin/bash
set -e
rustup update stable
rustup default stable
rustup target add aarch64-linux-android
rustc --version
cargo --version
cd crates/game
cargo quad-apk build
