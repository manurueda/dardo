#!/usr/bin/env bash
# What mac/voice/tests/linux.rs needs, and then the test: PipeWire and WirePlumber
# on a session bus and in folders of their own. Runs on Linux only, and needs no
# sound card. No microphone of this computer is opened: what plays a tone stands
# in for one.
#
# Ubuntu packages:
#   sudo apt-get install -y dbus pipewire pipewire-bin wireplumber libpipewire-0.3-dev clang
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)

if [ "$(uname -s)" != "Linux" ]; then
  echo "voice.sh runs on Linux only" >&2
  exit 2
fi

voice() {
  cargo test --locked --manifest-path "$ROOT/Cargo.toml" -p dardo-voice --features pipewire --test linux "$@"
}

if [ -z "${DARDO_VOICE_E2E:-}" ]; then
  voice --no-run
  # Short, as the name of a socket has to be.
  SCRATCH=$(mktemp -d)
  trap 'rm -rf -- "${SCRATCH:?}"' EXIT
  mkdir -m 700 "$SCRATCH/run" "$SCRATCH/state" "$SCRATCH/config"
  # WirePlumber leaves the sound cards and the headsets of this computer alone.
  # Version 0.4 reads that in Lua, and later ones do not.
  SETTINGS=$SCRATCH/config/wireplumber
  mkdir -p "$SETTINGS/main.lua.d" "$SETTINGS/bluetooth.lua.d" "$SETTINGS/wireplumber.conf.d"
  echo 'alsa_monitor.enabled = false' > "$SETTINGS/main.lua.d/51-no-devices.lua"
  echo 'bluez_monitor.enabled = false' > "$SETTINGS/bluetooth.lua.d/51-no-devices.lua"
  echo 'wireplumber.profiles = { main = { hardware.audio = disabled, hardware.bluetooth = disabled } }' \
    > "$SETTINGS/wireplumber.conf.d/no-devices.conf"
  XDG_RUNTIME_DIR="$SCRATCH/run" XDG_STATE_HOME="$SCRATCH/state" XDG_CONFIG_HOME="$SCRATCH/config" \
    DARDO_VOICE_E2E="$SCRATCH" dbus-run-session -- "$0"
  exit
fi

ALONE=without_pipewire_it_says_so
result=0
voice -- --nocapture --exact "$ALONE" || result=1
voice -- --nocapture --test-threads 1 --skip "$ALONE" || result=1
exit "$result"
