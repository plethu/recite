#!/usr/bin/env bash
set -euo pipefail
repo_root="${1:-$(git rev-parse --show-toplevel)}"
package_dir="$repo_root/Packages/com.recite.dialogue"
target_dir="${CARGO_TARGET_DIR:-$repo_root/target/companions-unity}"
version="$(
  jq --slurp --exit-status --raw-output \
    'if length == 1 then .[0].version else error("expected one package manifest") end' \
    "$package_dir/package.json"
)"
# Prebuilt recite-ffi libraries for several targets, as release candidates build them, replace the
# host build: RECITE_UNITY_LIBRARIES names a directory with one subdirectory per Rust target triple.
libraries="${RECITE_UNITY_LIBRARIES:-}"
work="$(mktemp -d "${TMPDIR:-/tmp}/recite-unity-bundle.XXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/package"
cp -a "$package_dir/." "$work/package/"
rm -rf "$work/package/Tests~/Headless/bin" "$work/package/Tests~/Headless/obj"
cp "$repo_root/LICENSE-MIT" "$repo_root/LICENSE-APACHE" "$work/package/"
# The native plugins link recite-ffi's dependencies, whose licences the package must carry.
"$repo_root/scripts/release/third-party-notices.sh" "$work/package/THIRD-PARTY-NOTICES.md" \
  "$repo_root/crates/recite-ffi/Cargo.toml" recite-ffi

# Writes a plugin's import settings: enabled for the Editor and the standalone player of one OS
# and CPU only.
write_meta() {
  local plugin="$1" guid="$2" os="$3" cpu="$4" standalone="$5"
  cat >"$plugin.meta" <<META
fileFormatVersion: 2
guid: $guid
PluginImporter:
  externalObjects: {}
  serializedVersion: 2
  iconMap: {}
  executionOrder: {}
  defineConstraints: []
  isPreloaded: 0
  isOverridable: 0
  isExplicitlyReferenced: 0
  validateReferences: 1
  platformData:
  - first:
      Any:
    second:
      enabled: 0
      settings: {}
  - first:
      Editor: Editor
    second:
      enabled: 1
      settings:
        CPU: $cpu
        OS: $os
  - first:
      Standalone: $standalone
    second:
      enabled: 1
      settings:
        CPU: $cpu
  userData:
  assetBundleName:
  assetBundleVariant:
META
}

# Places one target's library with its import settings. Linux x86_64 keeps the folder and GUID
# the package has always used, so existing installs and the host tests see no change.
place() {
  local triple="$1" native="$2" folder file os cpu standalone guid
  case "$triple" in
    x86_64-unknown-linux-gnu)
      folder=x86_64 file=librecite_ffi.so os=Linux cpu=x86_64 standalone=Linux64
      guid=08d0308e5291518db21b4f65c55aa916
      ;;
    # One universal library, because a universal player can't hold two plugins with one name.
    universal-apple-darwin) folder=macOS file=librecite_ffi.dylib os=OSX cpu=AnyCPU standalone=OSXUniversal ;;
    x86_64-pc-windows-msvc) folder=Windows/x86_64 file=recite_ffi.dll os=Windows cpu=x86_64 standalone=Win64 ;;
    aarch64-unknown-linux-gnu)
      # Unity has no Linux ARM64 Editor, and this package doesn't configure an ARM64 Linux player.
      echo "Skipping $triple: no Unity Editor for it" >&2
      return
      ;;
    *)
      echo "No Unity platform for target $triple" >&2
      exit 2
      ;;
  esac
  guid="${guid:-$(printf 'com.recite.dialogue/Runtime/Plugins/%s/%s' "$folder" "$file" | md5sum | cut -c1-32)}"
  mkdir -p "$work/package/Runtime/Plugins/$folder"
  cp "$native/$file" "$work/package/Runtime/Plugins/$folder/$file"
  write_meta "$work/package/Runtime/Plugins/$folder/$file" "$guid" "$os" "$cpu" "$standalone"
  required+=("package/Runtime/Plugins/$folder/$file" "package/Runtime/Plugins/$folder/$file.meta")
}

required=()
if [[ -n "$libraries" ]]; then
  suffix=""
  for directory in "$libraries"/*/; do
    place "$(basename "$directory")" "${directory%/}"
  done
else
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) suffix="-linux-x86_64" ;;
    *)
      echo 'Without RECITE_UNITY_LIBRARIES, this bundle builder supports Linux x86_64 only.' >&2
      exit 2
      ;;
  esac
  CARGO_TARGET_DIR="$target_dir" cargo build --manifest-path "$repo_root/Cargo.toml" -p recite-ffi --release
  mkdir -p "$work/host/x86_64-unknown-linux-gnu"
  cp "$target_dir/release/librecite_ffi.so" "$work/host/x86_64-unknown-linux-gnu/"
  place x86_64-unknown-linux-gnu "$work/host/x86_64-unknown-linux-gnu"
fi
# A package installed from a tarball is immutable, and Unity ignores assets without a .meta file
# there, so each plugin folder gets one with a GUID derived from its path.
while IFS= read -r folder; do
  relative="${folder#"$work/package/"}"
  [[ -f "$folder.meta" ]] && continue
  printf 'fileFormatVersion: 2\nguid: %s\nfolderAsset: yes\nDefaultImporter:\n  externalObjects: {}\n  userData:\n  assetBundleName:\n  assetBundleVariant:\n' \
    "$(printf 'com.recite.dialogue/%s' "$relative" | md5sum | cut -c1-32)" >"$folder.meta"
done < <(find "$work/package/Runtime/Plugins" -type d)
linux="$work/package/Runtime/Plugins/x86_64/librecite_ffi.so"
if [[ -f "$linux" ]] && ! nm -D "$linux" | rg -q ' recite_asset_info$'; then
  echo 'native library lacks asset-info ABI' >&2
  exit 1
fi
mkdir -p "$target_dir/bundles"
out="$target_dir/bundles/com.recite.dialogue-$version$suffix.tgz"
tar -C "$work" --sort=name --mtime='UTC 1970-01-01' --owner=0 --group=0 --numeric-owner -cf - package | gzip -n >"$out"
tar -tzf "$out" >"$work/entries"
for required in \
  package/package.json \
  package/THIRD-PARTY-NOTICES.md \
  package/Editor/ReciteCompiledImporter.cs \
  package/Tests/Editor/ReciteImporterTests.cs \
  package/Tests/Runtime/RecitePlayModeTests.cs \
  "${required[@]}"; do
  rg -Fxq "$required" "$work/entries" || {
    echo "UPM bundle is missing $required" >&2
    exit 1
  }
done
if rg -q '^package/Tests~/Headless/(bin|obj)(/|$)' "$work/entries"; then
  echo 'UPM bundle contains headless build output' >&2
  exit 1
fi
tar -xOf "$out" package/package.json | jq -se 'length == 1 and .[0].unity == "2022.3"' >/dev/null
echo 'UPM bundle contents passed.'
printf '%s\n' "$out"
