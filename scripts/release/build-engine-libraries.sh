#!/usr/bin/env bash
# Build the native libraries the Godot addon and Unity package carry for one release runner.
# Usage: build-engine-libraries.sh TARGET OUTPUT
#   Writes OUTPUT/<triple>/ with the libraries each engine loads for that triple.
#
# Only the dynamic libraries the engines load are built. The Apple silicon runner builds both
# macOS architectures and joins them into one universal library under universal-apple-darwin,
# because Unity's universal player can't hold two plugins with the same name and the Intel runner
# is already the slowest leg; the Intel runner builds none. Unity has no Linux Arm64 Editor, so
# that target carries only the Godot library.
set -euo pipefail

target="$1"
output="$2"
repo_root="$(git rev-parse --show-toplevel)"
target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"

# Builds the cdylibs for one triple, leaving them in target/<triple>/dist.
build() {
  local triple="$1" package
  shift
  for package in "$@"; do
    cargo rustc --locked --manifest-path "$repo_root/Cargo.toml" --profile dist --target "$triple" \
      -p "$package" --lib --crate-type cdylib
  done
}

# Copies named libraries from a triple's dist directory into OUTPUT/<directory>.
collect() {
  local triple="$1" directory="$2" library
  shift 2
  mkdir -p "$output/$directory"
  for library in "$@"; do
    cp "$target_dir/$triple/dist/$library" "$output/$directory/"
  done
}

case "$target" in
  x86_64-unknown-linux-gnu)
    build "$target" recite-godot recite-ffi
    collect "$target" "$target" librecite_godot.so librecite_ffi.so
    ;;
  aarch64-unknown-linux-gnu)
    build "$target" recite-godot
    collect "$target" "$target" librecite_godot.so
    ;;
  x86_64-pc-windows-msvc)
    build "$target" recite-godot recite-ffi
    collect "$target" "$target" recite_godot.dll recite_ffi.dll
    ;;
  aarch64-apple-darwin)
    rustup target add x86_64-apple-darwin
    for triple in aarch64-apple-darwin x86_64-apple-darwin; do
      build "$triple" recite-godot recite-ffi
    done
    mkdir -p "$output/universal-apple-darwin"
    for library in librecite_godot.dylib librecite_ffi.dylib; do
      lipo -create -output "$output/universal-apple-darwin/$library" \
        "$target_dir/aarch64-apple-darwin/dist/$library" "$target_dir/x86_64-apple-darwin/dist/$library"
      lipo "$output/universal-apple-darwin/$library" -verify_arch arm64 x86_64
    done
    ;;
  x86_64-apple-darwin)
    echo "The Apple silicon runner builds the universal macOS libraries." >&2
    exit 0
    ;;
  *)
    echo "No engine libraries for target $target" >&2
    exit 2
    ;;
esac

# Release builds strip symbols, so check each library still exports the entry point its engine
# looks up. LLVM's tools read ELF, Mach-O (both slices of a universal file) and PE alike.
tools="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin"
while IFS= read -r library; do
  case "$(basename "$library")" in
    *recite_godot*) symbol=gdext_rust_init ;;
    *) symbol=recite_asset_info ;;
  esac
  if [[ "$library" == *.dll ]]; then
    exports="$("$tools/llvm-readobj" --coff-exports "$library")"
  else
    exports="$("$tools/llvm-nm" --extern-only --defined-only --dynamic --arch=all "$library" 2>/dev/null \
      || "$tools/llvm-nm" --extern-only --defined-only --arch=all "$library")"
  fi
  grep -Eq "(^|[ _])$symbol\b" <<<"$exports" || {
    echo "$library does not export $symbol" >&2
    exit 1
  }
  echo "$library exports $symbol"
done < <(find "$output" -type f | LC_ALL=C sort)
