#!/usr/bin/env bash
# The tests with real windows, on a display of their own, and with a microphone, and
# what they need of Ubuntu.
set -euo pipefail
sudo apt-get update
sudo apt-get install -y --no-install-recommends xvfb openbox x11-xkb-utils at-spi2-core dbus dbus-x11 \
  libgtk-3-0t64 libpipewire-0.3-dev clang pipewire pipewire-bin wireplumber
exec linux/scripts/e2e.sh
