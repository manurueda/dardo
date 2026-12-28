#!/bin/sh
# Draws every picture of the README, dark and light: docs/readme/pictures.sh [LANGUAGE ...]
# It takes Chrome, or another Chromium in $CHROME, and `brew install imagemagick webp`.
set -eu
cd "$(dirname "$0")"
chrome=${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
[ $# -gt 0 ] || set -- $(ls texts | sed 's/\.md$//')

# draw LANGUAGE LOOK: one long screenshot, and then every picture out of it.
draw() {
  to=../../assets/readme/$1 look=$2 own=$work/$2
  mkdir -p "$to" "$own"
  "$chrome" --headless --disable-gpu --hide-scrollbars --allow-file-access-from-files --default-background-color=00000000 \
    --force-device-scale-factor=1.75 --window-size=960,12600 --virtual-time-budget=2500 \
    --user-data-dir="$own/chrome" --enable-logging=stderr --screenshot="$own/all.png" \
    "file://$PWD/pictures/page.html?look=$look&language=$1" > "$own/said" 2>&1
  # An error of the page is there, too: a text that is missing, a place that is not in the picture.
  if grep -i "uncaught" "$own/said"; then return 1; fi
  sed -n 's/.*picture \([a-z]*\) \([0-9x+]*\)".*/\1 \2/p' "$own/said" > "$own/places"
  [ -s "$own/places" ] || { cat "$own/said"; return 1; }
  # The screenshot is large, so it is read once for all of them.
  set --
  while read -r name place; do
    set -- "$@" '(' +clone -crop "$place" +repage -write "$own/$name.png" +delete ')'
  done < "$own/places"
  magick "$own/all.png" "$@" null:
  cut -d ' ' -f 1 "$own/places" | xargs -P 4 -I NAME cwebp -quiet -q 86 "$own/NAME.png" -o "$to/NAME-$look.webp"
}

for language; do
  cargo run --quiet -p dardo-readme -- words "$language" > pictures/texts.js
  draw "$language" dark &
  dark=$!
  draw "$language" light
  wait "$dark"
done
