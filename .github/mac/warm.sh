#!/usr/bin/env bash
# Each browser starts once, as on the Mac of somebody who uses it. Only what was started here is ended, by its number.
set -uo pipefail
T=${RUNNER_TEMP:?}
sw_vers
sysctl -n machdep.cpu.brand_string hw.ncpu
launchctl setenv METAL_ERROR_MODE 3
defaults write com.apple.WindowManager HasDisplayedShowDesktopEducation -bool true
defaults write -g ApplePersistenceIgnoreState -bool true
defaults write -g NSQuitAlwaysKeepsWindows -bool false
starts() { # NAME PROGRAM ARGS...
  local name=$1 program=$2; shift 2
  [ -x "$program" ] || { echo "no $name"; return; }
  "$program" "$@" > /dev/null 2>&1 &
  local pid=$!
  sleep 25
  kill "$pid"; wait "$pid" 2> /dev/null
  echo "$name was open: $(defaults read "${program%/MacOS/*}/Info" CFBundleShortVersionString)"
}
chromes=(--no-first-run --no-default-browser-check --use-mock-keychain about:blank)
starts Chrome "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --user-data-dir="$T/warm-chrome" "${chromes[@]}"
starts Edge "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" --user-data-dir="$T/warm-edge" "${chromes[@]}"
mkdir -p "$T/warm-firefox"
starts Firefox /Applications/Firefox.app/Contents/MacOS/firefox --no-remote --profile "$T/warm-firefox" about:blank
open -a Safari about:blank
sleep 15
osascript -l JavaScript -e 'ObjC.import("AppKit"); const all = $.NSRunningApplication.runningApplicationsWithBundleIdentifier("com.apple.Safari"); all.count ? all.objectAtIndex(0).terminate : 0'
echo "Safari was open: $(defaults read /Applications/Safari.app/Contents/Info CFBundleShortVersionString)"
touch "$T/warm"
