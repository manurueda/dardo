# What is tried this time. $1: behind or electron.
export PAYS_KINDS=pay
if [ "$1" = behind ]; then
  # A button of Firefox that has no name yet, behind other windows: before and after.
  for _ in 1 2 3; do
    PAYS_OLD=1 PAYS_CASES="first act, 10000 rows, at rest" run 120 firefox behind
    PAYS_CASES="first act, 10000 rows, at rest" run 120 firefox behind
  done
  PAYS_KINDS=open PAYS_CASES="first act, 10000 rows, at rest" run 120 firefox behind
  PAYS_CASES="frame of" run 300 chrome front
  for _ in 1 2 3; do
    for who in chrome edge; do PAYS_CASES="gone to 10000 rows" run 150 "$who" behind; done
  done
else
  mkdir -p "$T/electron"
  (cd "$T/electron" && npm init -y > /dev/null && npm install electron@latest 2>&1 | tail -1; node node_modules/electron/install.js 2>&1 | tail -1)
  export PAYS_ELECTRON="$T/electron/node_modules/electron/dist/Electron.app/Contents/MacOS/Electron"
  export PAYS_ELECTRON_MAIN="$T/electron/main.js"
  cat > "$PAYS_ELECTRON_MAIN" <<'JS'
const { app, BrowserWindow } = require('electron');
app.whenReady().then(() => {
  const window = new BrowserWindow({ x: 10, y: 40, width: 1000, height: 640 });
  window.loadURL(process.argv.find(one => one.startsWith('http')));
});
app.on('window-all-closed', () => app.quit());
JS
  ls "$PAYS_ELECTRON"
  PAYS_PAGES=text,drawn,shop,boxes,more run 300 electron rest
  PAYS_KINDS=pay,open PAYS_CASES="first act,gone" run 480 electron front
fi
