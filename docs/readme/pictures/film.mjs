// Makes the picture of the README that moves, dark and light: node docs/readme/pictures/film.mjs [LANGUAGE ...]
// It takes what ../pictures.sh takes. Each moment is drawn in the same place: elsewhere on a page the browser draws the
// same thing a little differently, and then the file is twice as large.
import { execFile, execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const here = dirname(fileURLToPath(import.meta.url));
const chrome = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const [WIDE, HIGH, TIMES, QUALITY] = [960, 700, 1.25, 74];
/** Of what stays on for longer, and how far around it a shadow can be too faint for the file to have a picture of it. */
const [QUALITY_AT_REST, AROUND] = [88, 40];
/** When something moves: from, until, and how often it is drawn, in milliseconds. In between it stands still. A window that
 * goes ends one of them: see `clean`. */
const MOVES = [
  [100, 1000, 50], [1300, 2100, 50], [2650, 3300, 50], [3300, 3900, 50], [4100, 4500, 130], [4950, 5700, 50], [5850, 6700, 50], [7050, 7400, 50],
  [7700, 8500, 50], [8500, 8600, 50], [10050, 10400, 50],
];
const AGAIN = 11200;
const TIMES_OF_IT = [...new Set(MOVES.flatMap(([from, until, every]) => {
  const all = [];
  for (let at = from; at < until; at += every) all.push(at);
  return [...all, until];
}))].sort((a, b) => a - b);

const work = mkdtempSync(join(tmpdir(), 'film-'));
const browser = spawn(chrome, ['--headless', '--disable-gpu', '--hide-scrollbars', '--allow-file-access-from-files',
  '--remote-debugging-port=0', `--user-data-dir=${join(work, 'chrome')}`, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const gone = new Promise((done) => browser.once('exit', done));
const port = new Promise((found) => {
  let said = '';
  browser.stderr.on('data', (more) => {
    const its = (said += more).match(/ws:\/\/127\.0\.0\.1:(\d+)/);
    if (its) found(its[1]);
  });
});

/** A page of its own in that browser. */
const page = async () => {
  const { webSocketDebuggerUrl } = await (await fetch(`http://127.0.0.1:${await port}/json/new?about:blank`, { method: 'PUT' })).json();
  const wire = new WebSocket(webSocketDebuggerUrl);
  await new Promise((open) => wire.addEventListener('open', open));
  const waits = new Map();
  wire.addEventListener('message', ({ data }) => {
    const { id, result, error } = JSON.parse(data);
    const [done, failed] = waits.get(id) ?? [];
    waits.delete(id);
    if (error) failed?.(new Error(error.message));
    else done?.(result);
  });
  let asked = 0;
  const ask = (method, params = {}) => new Promise((done, failed) => {
    waits.set((asked += 1), [done, failed]);
    wire.send(JSON.stringify({ id: asked, method, params }));
  });
  /** What a line of the page comes to. */
  const run = async (expression) => {
    const { result, exceptionDetails } = await ask('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };
  await ask('Emulation.setDeviceMetricsOverride', { width: WIDE, height: HIGH, deviceScaleFactor: TIMES, mobile: false });
  await ask('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
  return { ask, run };
};

const does = promisify(execFile);

/** Each picture of the file only says what is different from the one before, and with any loss what has moved leaves a
 * shadow. So the last one of a move shows all of the place anew where something moved. */
const clean = async (rough, look, to) => {
  const { stdout } = await does('webpmux', ['-info', rough]);
  const lines = stdout.split('\n').map((line) => line.trim().split(/\s+/)).filter(([number]) => /^\d+:$/.test(number));
  let start = TIMES_OF_IT[0];
  const all = await Promise.all(lines.map(async ([number, w, h, , x, y, lasts, , blends], i) => {
    const file = join(work, `${look}-of-it-${i}.webp`);
    await does('webpmux', ['-get', 'frame', String(i + 1), rough, '-o', file]);
    return { file, w: +w, h: +h, x: +x, y: +y, lasts: +lasts, blend: blends === 'yes' ? '+b' : '-b' };
  }));
  for (const one of all) {
    one.start = start;
    start += one.lasts;
  }
  for (const [i, [from, until]] of MOVES.entries()) {
    const moved = all.filter((one) => one.start > from && one.start <= until);
    const [[x, w], [y, h]] = [['x', 'w', WIDE], ['y', 'h', HIGH]].map(([side, size, whole]) => {
      const begins = Math.max(0, Math.min(...moved.map((one) => one[side])) - AROUND);
      const ends = Math.min(whole * TIMES, Math.max(...moved.map((one) => one[side] + one[size])) + AROUND);
      return [begins, ends - begins];
    });
    const file = join(work, `${look}-clean-${i}.webp`);
    const last = join(work, `${look}-${TIMES_OF_IT.indexOf(until)}.png`);
    await does('cwebp', ['-quiet', '-q', String(QUALITY_AT_REST), '-m', '6', '-crop', ...[x, y, w, h].map(String), last, '-o', file]);
    const shown = all.findIndex((one) => one.start <= until && until < one.start + one.lasts);
    const before = all[shown];
    const lasts = before.start + before.lasts - until;
    before.lasts -= lasts;
    all.splice(shown + 1, 0, { file, x, y, w, h, lasts, start: until, blend: '-b' });
    if (!before.lasts) all.splice(shown, 1);
  }
  const frames = all.flatMap(({ file, lasts, x, y, blend }) => ['-frame', file, `+${lasts}+${x}+${y}+0${blend}`]);
  await does('webpmux', [...frames, '-loop', '0', '-bgcolor', '0,0,0,0', '-o', to]);
};

const film = async ({ ask, run }, language, look) => {
  const its = `?look=${look}&language=${language}`;
  await ask('Page.navigate', { url: `file://${here}/film.html${its}` });
  while (!(await run(`location.search === '${its}' && document.readyState === 'complete'`))) await new Promise((done) => setTimeout(done, 50));
  await run('ready');
  const list = [];
  for (const [i, at] of TIMES_OF_IT.entries()) {
    await run(`show(${at})`);
    const { data } = await ask('Page.captureScreenshot', { format: 'png' });
    const file = join(work, `${look}-${i}.png`);
    writeFileSync(file, Buffer.from(data, 'base64'));
    list.push('-d', String((TIMES_OF_IT[i + 1] ?? AGAIN) - at), file);
  }
  const rough = join(work, `${look}.webp`);
  await does('img2webp', ['-loop', '0', '-lossy', '-q', String(QUALITY), '-m', '4', '-kmin', '9999', '-kmax', '10000', ...list, '-o', rough]);
  const to = join(here, '../../../assets/readme', language, `list-${look}-moves.webp`);
  await clean(rough, look, to);
  console.log(`${language} ${look}: ${TIMES_OF_IT.length} pictures, ${Math.round(statSync(to).size / 1000)} KB`);
};

try {
  const pages = { dark: await page(), light: await page() };
  const languages = process.argv.length > 2 ? process.argv.slice(2) : readdirSync(join(here, '../texts')).map((name) => name.replace('.md', ''));
  for (const language of languages) {
    writeFileSync(join(here, 'texts.js'), execFileSync('cargo', ['run', '--quiet', '-p', 'dardo-readme', '--', 'words', language], { cwd: here }));
    await Promise.all(['dark', 'light'].map((look) => film(pages[look], language, look)));
  }
} finally {
  browser.kill();
  await gone;
  rmSync(work, { recursive: true, force: true, maxRetries: 5 });
}
