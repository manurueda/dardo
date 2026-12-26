#!/bin/sh
# Makes the moving picture of the README, dark and light: docs/readme/pictures/film.sh [LANGUAGE ...]
# It takes what ../pictures.sh takes. Each look of a language is some 120 pictures and half a minute.
set -eu
cd "$(dirname "$0")"
chrome=${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
[ $# -gt 0 ] || set -- $(ls ../texts | sed 's/\.md$//')

# When something moves, from and to, in milliseconds: there is a picture every 50. Between those, one stands still.
moves='100 2100 2650 3900 4100 4500 4950 5700 5850 6750 7050 7400 7700 8650 10050 10400'
times=$(echo "$moves" | awk '{ for (i = 1; i < NF; i += 2) for (at = $i; at <= $(i + 1); at += 50) printf "%d ", at }')

for language; do
  mkdir -p "$work/$language"
  cp -R . "$work/$language/pictures"
  (cd .. && cargo run --quiet -p dardo-readme -- words "$language") > "$work/$language/pictures/texts.js"
  # The letters are where they were.
  sed -i.old "s|\.\./\.\./\.\./|$(cd ../../.. && pwd)/|" "$work/$language/pictures/kit.css"
  for look in dark light; do
    set -- $times
    count=0
    while [ $# -gt 0 ]; do
      some=$1 && shift
      for _ in 2 3 4 5 6 7 8 9 10 11 12; do [ $# -eq 0 ] || { some=$some,$1 && shift; }; done
      page=$(printf '%02d' "$count")
      "$chrome" --headless --disable-gpu --hide-scrollbars --allow-file-access-from-files --default-background-color=00000000 \
        --force-device-scale-factor="${SCALE:-1.5}" --window-size=960,8400 --virtual-time-budget=2500 \
        --user-data-dir="$work/chrome" --enable-logging=stderr --screenshot="$work/page.png" \
        "file://$work/$language/pictures/film.html?look=$look&language=$language&at=$some" > "$work/said" 2>&1
      if grep -i "uncaught" "$work/said"; then exit 1; fi
      high=$(magick identify -format '%h' "$work/page.png")
      magick "$work/page.png" -crop "x$((high / 12))" +repage "$work/$look-$page-%02d.png"
      count=$((count + 1))
    done
    # What stands still does so until the next one.
    set -- $times
    list=''
    for one in "$work/$look"-*.png; do
      [ $# -gt 0 ] || break
      at=$1 && shift
      list="$list -d $((${1:-11200} - at)) $one"
    done
    img2webp -loop 0 -lossy -q "${QUALITY:-80}" -m 6 -kmin 9999 -kmax 10000 $list -o "../../../assets/readme/$language/list-$look-moves.webp" > /dev/null
    rm "$work/$look"-*.png
  done
done
