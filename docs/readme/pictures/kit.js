// What the pictures are made of. A place is x and y in the card, or the name of something in it (`data-id`).
const asked = new URLSearchParams(location.search);
const look = asked.get('look') || 'dark', language = asked.get('language') || 'en';
document.documentElement.className = look;
document.documentElement.lang = language;

/** A text of the language: `docs/readme/texts/LANGUAGE.md` has them all. */
const t = (key) => {
  const text = window.TEXT[key];
  if (text === undefined) throw new Error('no text is called ' + key);
  return text;
};
/** A number as the language writes it. */
const number = (value, digits = 0) => value.toLocaleString(language, { minimumFractionDigits: digits });
/** What stands between two stars matters. */
const marked = (text) => text.replace(/\*(.+?)\*/g, '<em>$1</em>');
/** A word like “mets-le” stays on one line. */
const whole = (text) => text.replace(/(\p{L})-(?=\p{L})/gu, '$1-\u2060');
/** A text that finds its own lines. In Japanese and Chinese, which have no spaces, they end where a clause does, and else where
 * a word does: that is in kit.css. What is said within a sentence stays together. */
const flows = (text) => {
  if (!['ja', 'zh'].includes(language)) return whole(text);
  const clause = /^[「“][^」”]*[」”]$/.test(text) ? /[^、，。：？]+[、，。：？]*[」”]?/g : /(?:「[^」]*」|“[^”]*”|[^、，。：？「“])+[、，。：？]*/g;
  return text.replace(/<br>/g, '').replace(clause, '<span style="display:inline-block">$&</span>');
};
/** As the page has it: two stars. */
const strong = (text) => whole(text).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>');

const svg = (wide, high, box, inner) => `<svg width="${wide}" height="${high}" viewBox="${box}" fill="none">${inner}</svg>`;
const BODY = 'M3 3C3.26 2.74 3.62 2.63 3.98 2.7C12.16 4.24 19.86 7.65 26.5 12.67C27.16 13.17 27.4 14.06 27.07 14.82C26.73 15.58 25.92 16.02 25.1 15.87C22.21 15.37 19.29 15.04 16.36 14.9C15.97 14.88 15.58 15.02 15.3 15.3C15.02 15.58 14.88 15.97 14.9 16.36C15.04 19.29 15.37 22.21 15.87 25.1C16.02 25.92 15.58 26.73 14.82 27.07C14.06 27.4 13.17 27.16 12.67 26.5C7.65 19.86 4.24 12.16 2.7 3.98C2.63 3.62 2.74 3.26 3 3Z';
const NEEDLE = 'M6.39 6.39C8.27 7.42 10.57 9.01 14.72 13.16C20.03 18.48 20.89 20.46 22.8 22.8C20.46 20.89 18.48 20.03 13.16 14.72C9.01 10.57 7.42 8.27 6.39 6.39Z';
const LIGHT = ['#E6FBFF', '#58D3FF', '#3F7BFF', '#7C54FF', '#E874D2'];

let drawn = 0;
/** Dardo's arrow in its light. */
const arrow = (x, y, times = 1.75) => {
  const id = `arrow${++drawn}`, side = 72 * times;
  const body = LIGHT.map((colour, i) => `<stop offset="${i / 4}" stop-color="${colour}"/>`).join('');
  const glow = [.55, .28, .09, 0].map((much, i) => `<stop offset="${i / 3}" stop-color="${LIGHT[i > 1 ? 2 : 1]}" stop-opacity="${much}"/>`).join('');
  return `<div class="at" style="left:${x - side / 2}px;top:${y - side / 2}px">${svg(side, side, '-21 -21 72 72', `<defs>
    <linearGradient id="${id}" x1="2.8" y1="2.8" x2="23.8" y2="23.8" gradientUnits="userSpaceOnUse">${body}</linearGradient>
    <radialGradient id="${id}glow" cx="15" cy="15" r="32" gradientUnits="userSpaceOnUse">${glow}</radialGradient></defs>
    <circle cx="15" cy="15" r="32" fill="url(#${id}glow)"/><path d="${BODY}" fill="url(#${id})" stroke="#fff" stroke-opacity=".55" stroke-width=".75" stroke-linejoin="round"/><path d="${NEEDLE}" fill="#fff"/>`)}</div>`;
};
/** The pointer of the Mac: its tip is at the place. */
const pointer = (x, y) => `<div class="at" style="left:${x - 3}px;top:${y - 3}px">${svg(32, 45, '0 0 20 28', '<path d="M2 2v18.500l4.400-4.200 2.900 6.800 3.500-1.500-2.900-6.700h6.100z" fill="#000" stroke="#fff" stroke-width="1.700" stroke-linejoin="round"/>')}</div>`;

const glass = (kind, inner) => ({ kind, inner });
const says = (text) => glass('pill answer', `<span>${marked(text)}</span>`);
const hears = (text, heard) => glass('pill', `<span>${text.slice(0, heard)}<span class="faint">${text.slice(heard)}</span></span>`);
const stops = (what) => glass('stops', `<p>${what}</p><p>${t('word.cancel').replace(/\*(.+?)\*/, '<u>$1</u>')}</p>`);
/** The arrow beside the pointer, and what it shows. All of it moves to the left when the words are too long for the card.
 * `x` can be the name of something: it goes to its middle, or, with two numbers for `y`, so far from its right side. */
const dardo = (x, y, shown, { alone } = {}) => {
  const at = typeof x === 'string' ? `data-to="${x}"${y ? ` data-off="${y}"` : ''}` : `style="left:${x}px;top:${y}px"`;
  return `<div class="at" data-fits ${at}>${shown ? `<div class="glass ${shown.kind}" style="left:70px;top:56px">${shown.inner}</div>` : ''}${arrow(49, 46)}${alone ? '' : pointer(0, 0)}</div>`;
};
const ring = (id, wide, high) => `<div class="at" data-to="${id}"><div class="at" style="left:${-wide / 2}px;top:${-high / 2}px;width:${wide}px;height:${high}px;border-radius:${high / 2}px;border:5px solid #58d3ff;box-shadow:0 0 0 7px rgb(124 84 255 / .45), 0 0 44px rgb(88 211 255 / .6)"></div></div>`;
/** Puts everything in its place, once the letters are there: the words of a language can be long. */
const settle = () => {
  const inCard = (one) => [one.closest('.card'), one.closest('.card').getBoundingClientRect(), one.getBoundingClientRect()];
  // Whatever belongs to something in the card goes to its middle.
  for (const one of document.querySelectorAll('[data-to]')) {
    const [card, all] = inCard(one), on = card.querySelector(`[data-id="${one.dataset.to}"]`);
    if (!on) throw new Error('nothing is called ' + one.dataset.to);
    const its = on.getBoundingClientRect(), [right, down] = one.dataset.off ? one.dataset.off.split(',').map(Number) : [-its.width / 2, 0];
    one.style.left = `${its.right - all.left + right}px`;
    one.style.top = `${its.top - all.top + its.height / 2 + down}px`;
  }
  // What Dardo shows stays in the card, with some air beside it. The window that it points at goes along, as far as it can:
  // what is still too long then has smaller letters.
  for (const one of document.querySelectorAll('[data-fits]')) {
    const [card, all] = inCard(one), shown = one.querySelector('.glass') || one;
    const over = () => shown.getBoundingClientRect().right - (all.right - 26);
    const under = one.dataset.off && card.querySelector(`[data-id="${one.dataset.to}"]`).closest('.window');
    const by = under ? Math.min(over(), under.offsetLeft - 26) : over();
    if (by > 0) for (const moves of under ? [one, under] : [one]) moves.style.left = `${moves.offsetLeft - by}px`;
    for (let size = 27; under && over() > .5 && size > 20; size -= .5) shown.style.fontSize = `${size}px`;
  }
  // A line of a title stays one line.
  for (const title of document.querySelectorAll('.card h2 span')) {
    const [, all] = inCard(title);
    for (let size = parseFloat(getComputedStyle(title).fontSize); title.getBoundingClientRect().width > all.width - 60; size -= 1) title.style.fontSize = `${size}px`;
  }
};

const app = (name, [x, y, wide, high], inner) => `<div class="window" style="left:${x}px;top:${y}px;width:${wide}px;height:${high}px"><div class="bar"><i style="background:#ff5f57"></i><i style="background:#febc2e"></i><i style="background:#28c840"></i><b>${name}</b></div>${inner}</div>`;
const CHECK = svg(27, 27, '0 0 24 24', '<path d="M5 12.500l4.500 4.500L19 7.500" stroke="currentColor" stroke-width="2.600" stroke-linecap="round" stroke-linejoin="round"/>');
const NOW = svg(27, 27, '1 1 28 28', `<path d="${BODY}" fill="#3F7BFF"/><path d="${NEEDLE}" fill="#fff"/>`);
/** `through`: how much of its words is crossed off, from 0 to 1. */
const task = ([state, text, through = state === 'done' ? 1 : 0]) => `<div class="task ${state}">${{ done: CHECK, now: NOW }[state] || '<i></i>'}<span data-text="${text}" style="background-size:${100 * through}% 2px">${text}</span></div>`;
/** What is long: a bar with what all of it is about, its light so much of the way along the edge, and under that the list.
 * `share`: how far all of it has come, by itself half of the task that it is at. `out`: how much of the list is out. */
const work = (x, y, what, step, tasks, { share = (tasks.findIndex(([state]) => state === 'now') + .5) / tasks.length, out = 1, seen = 1 } = {}) => {
  const around = 34 * Math.PI, circle = (more) => `<circle cx="20" cy="20" r="17" stroke-width="3" ${more}/>`;
  const ring = circle('stroke="var(--quiet)" stroke-opacity=".5"') + circle(`stroke="#4ba8ff" stroke-linecap="round" stroke-dasharray="${around * share} ${around}" transform="rotate(-90 20 20)"`);
  const dart = `<g transform="translate(12.200 12.200) scale(.62)"><path d="${BODY}" fill="#4592ff"/><path d="${NEEDLE}" fill="#fff"/></g>`;
  const tick = '<path d="M13 20.500l5 5L27.500 15.500" stroke="#4ba8ff" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>';
  return `<div class="at work" data-fits style="left:${x}px;top:${y - 24 * (1 - seen)}px;opacity:${seen}"><div class="glass step">${svg(40, 40, '0 0 40 40', ring + (share === 1 ? tick : dart))}<b>${what}</b><span>${step}</span>${share ? `<i style="right:${100 * (1 - share)}%"><u style="width:${100 / share}%"></u></i>` : ''}</div>
    <div class="out" style="clip-path:inset(-14px -60px ${out < 1 ? 100 * (1 - out) + '%' : '-60px'} -60px)"><div class="glass list" style="transform:translateY(${-60 * (1 - out)}px);opacity:${Math.min(1, 3 * out)}">${tasks.map(task).join('')}</div></div></div>`;
};
