#!/usr/bin/env bash
# Downloads the pinned VS Code into a new DIRECTORY and prints the path of its executable.
set -euo pipefail

if (($# != 1)); then
  echo "Usage: scripts/editors/download-vscode.sh DIRECTORY" >&2
  exit 2
fi
directory="$1"
scripts="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=scripts/editors/vscode-release.sh
source "$scripts/editors/vscode-release.sh"

mkdir -p "$(dirname "$directory")"
mkdir "$directory"
archive="$directory/archive"
"$scripts/download.sh" \
  "https://update.code.visualstudio.com/$VSCODE_VERSION/$VSCODE_PLATFORM/stable" \
  "$VSCODE_SHA256" "$archive"
case "$VSCODE_PLATFORM" in
  linux-x64)
    tar -xzf "$archive" --strip-components=1 -C "$directory"
    executable="$directory/code"
    ;;
  win32-x64-archive)
    # Git Bash has no unzip, and its own tar can't read zips; the one in Windows can.
    "$SYSTEMROOT/System32/tar.exe" -xf "$archive" -C "$directory"
    executable="$directory/Code.exe"
    ;;
  darwin-arm64)
    unzip -q "$archive" -d "$directory"
    executable="$directory/Visual Studio Code.app/Contents/MacOS/Code"
    ;;
esac
rm "$archive"
if [[ ! -x "$executable" ]]; then
  echo "VS Code archive does not contain $executable" >&2
  exit 1
fi
printf '%s\n' "$executable"
