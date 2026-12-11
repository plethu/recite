#!/usr/bin/env bash
set -euo pipefail

repo_root="$(git rev-parse --show-toplevel)"
destination="${1:-$repo_root/target/godot-addon}"
profile="${RECITE_GODOT_PROFILE:-release}"
case "$profile" in
  release) cargo_profile=(--release) ;;
  debug) cargo_profile=() ;;
  *)
    echo "RECITE_GODOT_PROFILE must be release or debug" >&2
    exit 2
    ;;
esac
if [[ -n "${CARGO_TARGET_DIR:-}" && "$CARGO_TARGET_DIR" != /* ]]; then
  cargo_target_dir="$repo_root/$CARGO_TARGET_DIR"
else
  cargo_target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
fi
export CARGO_TARGET_DIR="$cargo_target_dir"
mkdir -p "$destination"
marker="$destination/.recite-godot-package"
if [[ ! -f "$marker" && (-e "$destination/addons/recite" || -e "$destination/examples/basic-dialogue") ]]; then
  echo "Refusing to replace an unmarked addon or example at $destination; use a dedicated package output directory." >&2
  exit 2
fi

# Prebuilt libraries for several targets, as release candidates build them, replace the host build:
# RECITE_GODOT_LIBRARIES names a directory with one subdirectory per Rust target triple.
libraries="${RECITE_GODOT_LIBRARIES:-}"
if [[ -n "$libraries" ]]; then
  [[ -d "$libraries" ]] || {
    echo "RECITE_GODOT_LIBRARIES is not a directory: $libraries" >&2
    exit 2
  }
else
  cargo build --locked -p recite-godot --manifest-path "$repo_root/Cargo.toml" "${cargo_profile[@]}"
fi

# Godot's platform, architecture and library filename for a Rust target triple.
godot_platform() {
  case "$1" in
    x86_64-unknown-linux-gnu) echo "linux x86_64 librecite_godot.so" ;;
    aarch64-unknown-linux-gnu) echo "linux arm64 librecite_godot.so" ;;
    universal-apple-darwin) echo "macos universal librecite_godot.dylib" ;;
    x86_64-pc-windows-msvc) echo "windows x86_64 recite_godot.dll" ;;
    *) return 1 ;;
  esac
}

stage="$(mktemp -d "${TMPDIR:-/tmp}/recite-godot-package.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/addons/recite/bin" "$stage/examples/basic-dialogue"
cp -R "$repo_root/addons/recite/." "$stage/addons/recite/"
tar -C "$repo_root/examples/godot/basic-dialogue" \
  --exclude='./.godot' --exclude='*.recitec' -cf - . \
  | tar -C "$stage/examples/basic-dialogue" -xf -
if [[ -n "$libraries" ]]; then
  extension="$stage/addons/recite/recite.gdextension"
  sed '/^\[libraries\]/,$d' "$repo_root/addons/recite/recite.gdextension" >"$extension"
  printf '[libraries]\n\n' >>"$extension"
  found=0
  for directory in "$libraries"/*/; do
    triple="$(basename "$directory")"
    spec="$(godot_platform "$triple")" || {
      echo "No Godot platform for target $triple" >&2
      exit 2
    }
    read -r platform arch file <<<"$spec"
    mkdir -p "$stage/addons/recite/bin/$platform-$arch"
    cp "$directory/$file" "$stage/addons/recite/bin/$platform-$arch/"
    for build in debug release; do
      # A universal macOS library serves every architecture, so its entry names none.
      key="$platform.$build"
      [[ "$arch" == universal ]] || key="$key.$arch"
      printf '%s = "res://addons/recite/bin/%s-%s/%s"\n' "$key" "$platform" "$arch" "$file" >>"$extension"
    done
    found=$((found + 1))
  done
  ((found > 0)) || {
    echo "No target libraries under $libraries" >&2
    exit 2
  }
else
  cp "$cargo_target_dir/$profile/librecite_godot.so" "$stage/addons/recite/bin/"
fi
cp "$repo_root/LICENSE-MIT" "$repo_root/LICENSE-APACHE" "$stage/addons/recite/"
# The addon links MPL-2.0 Godot bindings among its dependencies; regenerate their notices when
# the locked graph or this crate's features change.
notices="$cargo_target_dir/notices/recite-godot/THIRD-PARTY-NOTICES.md"
if [[ ! "$notices" -nt "$repo_root/Cargo.lock" || ! "$notices" -nt "$repo_root/crates/recite-godot/Cargo.toml" ]]; then
  "$repo_root/scripts/release/third-party-notices.sh" "$notices" "$repo_root/crates/recite-godot/Cargo.toml" recite-godot
fi
cp "$notices" "$stage/addons/recite/"

# The output directory may contain a consumer project. Replace only paths
# owned by this package, and never touch its authored dialogue or scenes.
rm -rf "$destination/addons/recite" "$destination/examples/basic-dialogue"
mkdir -p "$destination/addons" "$destination/examples"
cp -R "$stage/addons/recite" "$destination/addons/"
cp -R "$stage/examples/basic-dialogue" "$destination/examples/"
tar --sort=name --mtime='@0' --owner=0 --group=0 --numeric-owner \
  --format=ustar -C "$stage" -cf - addons examples | gzip -n >"$destination/recite-godot-addon.tar.gz"
printf 'Recite Godot package output; only addons/recite and examples/basic-dialogue are replaced.\n' >"$marker"
echo "$destination/addons/recite"
