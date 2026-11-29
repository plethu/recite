#!/usr/bin/env bash
# Install named package sets into the CI image (scripts/ci/Dockerfile); jobs that need them run in
# that image instead of installing from the Ubuntu archive. Canonical's archive and security hosts
# fail for hours at a time, so a failed attempt moves every Ubuntu source to the next mirror instead
# of failing the image build.
set -euo pipefail

usage() {
  echo "usage: $0 SET..." >&2
  echo "sets: base writer-native writer-build lsp-display profiling" >&2
  exit 2
}

packages() {
  case "$1" in
    # What hosted runners provide and container jobs need: checkout, compilers, cache archives.
    base)
      echo build-essential ca-certificates curl git gnupg sudo unzip xz-utils zstd python3 tzdata
      ;;
    # Writer contracts, coverage and timing: build headers plus the Wayland and AT-SPI test host.
    writer-native)
      echo libssl-dev pkg-config gettext cmake libgtk-3-dev libclang-dev libxkbcommon-x11-0 \
        cage wtype grim wl-clipboard libvulkan1 mesa-vulkan-drivers dbus-x11 python3-gi \
        gir1.2-atspi-2.0 at-spi2-core
      ;;
    writer-build)
      echo libssl-dev pkg-config cmake libgtk-3-dev libclang-dev libxkbcommon-x11-0 libvulkan1 \
        mesa-vulkan-drivers libwayland-client0 binutils xvfb dbus-x11 libglib2.0-bin
      ;;
    lsp-display) echo xvfb libasound2t64 libnss3 libgbm1 libgtk-3-0 ;;
    profiling) echo valgrind ;;
    *)
      echo "unknown package set: $1" >&2
      usage
      ;;
  esac
}

[[ $# -gt 0 ]] || usage
selected=()
for set in "$@"; do
  names="$(packages "$set")"
  read -ra listed <<<"$names"
  selected+=("${listed[@]}")
done

apt_options=(
  -o Acquire::Retries=3
  -o Acquire::http::Timeout=30
  -o Acquire::https::Timeout=30
  # A failed index fetch otherwise leaves stale lists and surfaces later as a missing package.
  -o APT::Update::Error-Mode=any
)
mirrors=(
  http://azure.archive.ubuntu.com/ubuntu/
  https://mirrors.edge.kernel.org/ubuntu/
)

# Image builds run as root without sudo; hosted runners use passwordless sudo.
as_root() {
  if [[ $EUID -eq 0 ]]; then
    "$@"
  else
    sudo "$@"
  fi
}

attempt() {
  as_root apt-get "${apt_options[@]}" update \
    && as_root env DEBIAN_FRONTEND=noninteractive \
      apt-get "${apt_options[@]}" install -y "${selected[@]}"
}

use_mirror() {
  local sources=(/etc/apt/sources.list.d/*.sources /etc/apt/sources.list)
  local existing=()
  for file in "${sources[@]}"; do
    [[ -f "$file" ]] && existing+=("$file")
  done
  as_root sed -i -E \
    "s#https?://([a-z0-9.-]+\.)?(archive|security)\.ubuntu\.com/ubuntu/?#$1#g" \
    "${existing[@]}"
}

attempt && exit 0
for mirror in "${mirrors[@]}"; do
  echo "::warning title=Ubuntu archive unavailable::Retrying package installation from $mirror"
  use_mirror "$mirror"
  attempt && exit 0
done
echo "::error title=Ubuntu packages unavailable::Every configured Ubuntu mirror failed"
exit 1
