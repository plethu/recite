#!/usr/bin/env bash
# Drives Zed's window for check-zed-host.sh: keys, palette commands, cursor placement and screenshots.
# Uses that script's host_env, timeout_seconds, probe_dir and project_dir.

press() {
  "${host_env[@]}" wtype "$@"
}
type_text() {
  "${host_env[@]}" wtype -d 4 -- "$1"
}
screen_hash() {
  "${host_env[@]}" grim - | sha256sum | awk '{print $1}'
}
# Wait until Zed's window holds still on something other than the given screens, so typing never
# reaches a prompt that hasn't opened or a list that hasn't filled. Sets `screen` to the result.
wait_for_new_screen() {
  local deadline=$((SECONDS + timeout_seconds))
  local previous="" unchanged=0
  while ((SECONDS < deadline)); do
    screen="$(screen_hash)"
    if [[ "$screen" == "$previous" && " $* " != *" $screen "* ]]; then
      ((unchanged += 1))
      ((unchanged < 3)) || return 0
    else
      unchanged=0
    fi
    previous="$screen"
    sleep 0.3
  done
  echo "Zed's window did not change as expected" >&2
  capture unexpected-screen
  return 1
}
# Run a palette command. Sets `palette_screens` to the screens seen before it ran.
run_from_palette() {
  wait_for_new_screen
  palette_screens=("$screen")
  press -M ctrl -M shift -k p -m shift -m ctrl
  wait_for_new_screen "${palette_screens[@]}"
  palette_screens+=("$screen")
  type_text "$1"
  wait_for_new_screen "${palette_screens[@]}"
  palette_screens+=("$screen")
  press -k Return
}
# Run a palette command that opens a prompt, menu or list, and wait for it.
open_from_palette() {
  run_from_palette "$1"
  wait_for_new_screen "${palette_screens[@]}"
}
open_file() {
  local path="$1"
  # Zed's documented file picker action is Ctrl-P on Linux. Unlike a
  # command-palette search, this leaves the selected path in the picker rather
  # than accidentally inserting it into the current buffer.
  local editor picker
  wait_for_new_screen
  editor="$screen"
  press -M ctrl -k p -m ctrl
  wait_for_new_screen "$editor"
  picker="$screen"
  # A project-relative path keeps excluded host fixtures addressable without
  # allowing the file finder to create a new root-level buffer when a nested
  # basename is not indexed as a unique result.
  type_text "${path#"$project_dir/"}"
  wait_for_new_screen "$editor" "$picker"
  local results="$screen"
  press -k Return
  wait_for_new_screen "$editor" "$picker" "$results"
}
place_cursor_in_divert() {
  press -M ctrl -k f -m ctrl
  type_text '-> work'
  press -k Return
  press -k Escape
  press -k Left
  for _ in {1..5}; do
    press -k Right
  done
}
place_cursor_in_definition() {
  press -M ctrl -k f -m ctrl
  type_text ':: work'
  press -k Return
  press -k Escape
  press -k Left
  for _ in {1..5}; do
    press -k Right
  done
}
place_cursor_in_missing_id() {
  press -M ctrl -k f -m ctrl
  type_text '>'
  press -k Return
  sleep 1
  press -k Escape
  sleep 1
  press -k Left
  press -M shift -k Right -m shift
  sleep 1
}
place_cursor_after_non_bmp() {
  # Start from the document beginning so the first `if` match is the one on
  # the marker line, not the later malformed condition fixture.
  press -M ctrl -k Home -m ctrl
  press -M ctrl -k f -m ctrl
  # The ASCII token starts immediately after the marker and separator at
  # UTF-16 character 14; collapsing its search selection lands there without
  # depending on editor-specific Unicode cursor movement.
  type_text 'if you'
  press -k Return
  press -k Escape
  press -k Left
}
capture() {
  local name="$1"
  "${host_env[@]}" grim "$probe_dir/$name.png"
  [[ -s "$probe_dir/$name.png" ]] || {
    echo "grim produced an empty screenshot: $name" >&2
    return 1
  }
  capture_hash="$(sha256sum "$probe_dir/$name.png" | awk '{print $1}')"
  printf '%s_sha256=%s\n' "$name" "$capture_hash"
}
