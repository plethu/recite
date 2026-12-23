# shellcheck shell=bash disable=SC2034
# The official VS Code build the editor checks run, for the current platform.
# Checksums come from https://update.code.visualstudio.com/api/versions/VERSION/PLATFORM/stable.
VSCODE_VERSION="1.136.1"
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)
    VSCODE_PLATFORM="linux-x64"
    VSCODE_SHA256="9b4a54f0d49beaa413eda137d00c6541a639300d479efcac566ad13419409218"
    ;;
  MINGW*-x86_64 | MSYS*-x86_64)
    VSCODE_PLATFORM="win32-x64-archive"
    VSCODE_SHA256="deca16ea5c4d71ece23e50af57632bba3abd0e3577c3c8bfbcdd90b03f11e402"
    ;;
  Darwin-arm64)
    VSCODE_PLATFORM="darwin-arm64"
    VSCODE_SHA256="bd15a1b26cd10ba84900f7bd30f21d51eef268828e1e15a8ac1f97f99620bbe5"
    ;;
  *)
    echo "no VS Code build is pinned for $(uname -s) $(uname -m)" >&2
    exit 2
    ;;
esac
