#!/bin/bash
set -euo pipefail

PKG=com.bakrlabs.atcsim
LIB=atc_sim
OUT=android/app/src/main/java

MQ=$(cargo metadata --manifest-path crates/game/Cargo.toml --format-version 1 \
  | jq -r '.packages[] | select(.name=="miniquad") | .manifest_path' | xargs dirname)
echo "miniquad: $MQ"

PKG_DIR="$OUT/${PKG//./\/}"
mkdir -p "$PKG_DIR" "$OUT/quad_native"

fill() {
  sed -e "s/TARGET_PACKAGE_NAME/$PKG/g" -e "s/LIBRARY_NAME/$LIB/g" "$1" > "$2"
}
fill "$MQ/java/MainActivity.java" "$PKG_DIR/MainActivity.java"
fill "$MQ/java/QuadNative.java" "$OUT/quad_native/QuadNative.java"

if grep -rn "TARGET_PACKAGE_NAME\|LIBRARY_NAME" "$PKG_DIR/MainActivity.java" "$OUT/quad_native"; then
  echo "unfilled placeholder left in the Java glue" >&2
  exit 1
fi
grep -n "^package" "$PKG_DIR/MainActivity.java" "$OUT/quad_native/QuadNative.java"
