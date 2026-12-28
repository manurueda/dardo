// What stands at the top of the page, on its own ground: the downloads, how it works, and what one can say.

/** The colours of the arrow, from the first thing to the last. */
const RAINBOW = [['#4fc6ff', '#3f8bff'], ['#46a2ff', '#3f7bff'], ['#3f7bff', '#5a62ff'], ['#5b6cff', '#6d55ff'], ['#7467ff', '#8a50f8'], ['#8f63fb', '#a753ea'], ['#ab62ee', '#c75cdb'], ['#ca68e2', '#e6709f']];
const sign = (paths, side = 40, wide = 2) => svg(side, side, '0 0 24 24', `<g stroke="currentColor" stroke-width="${wide}" stroke-linecap="round" stroke-linejoin="round">${paths}</g>`);
const SIGNS = {
  mac: '<rect x="4.5" y="5" width="15" height="10.5" rx="1.8"/><path d="M2.5 18.5h19"/>',
  windows: '<rect x="3" y="4.5" width="18" height="15" rx="2.6"/><path d="M3 9h18M6 6.8h.01M8.6 6.8h.01"/>',
  linux: '<rect x="3" y="4.5" width="18" height="15" rx="2.6"/><path d="M7 10l2.8 2.3L7 14.6M12.5 15h4.2"/>',
  now: '<path d="M13 3L5.5 13.5h5.2L10 21l8.5-11h-5.7z"/>',
  write: '<path d="M4 20l.9-4.2L16.3 4.4a2 2 0 0 1 2.9 0l.4.4a2 2 0 0 1 0 2.9L8.2 19.1zM14 6.7l3.3 3.3"/>',
  find: '<circle cx="10.8" cy="10.8" r="6.3"/><path d="M15.6 15.6L20.5 20.5"/>',
  long: '<path d="M10.5 6H20M10.5 12H20M10.5 18H20M3.8 6l1.5 1.5L8 4.7M3.8 12l1.5 1.5L8 10.7M4 18h3"/>',
  again: '<path d="M4 11.5A6 6 0 0 1 10 6h9M16 3l3 3-3 3M20 12.5a6 6 0 0 1-6 5.5H5M8 21l-3-3 3-3"/>',
  keep: '<path d="M7 4h10a1 1 0 0 1 1 1v15.5l-6-4.2-6 4.2V5a1 1 0 0 1 1-1z"/>',
  pay: '<rect x="3" y="5.5" width="18" height="13" rx="2.8"/><path d="M3 10.2h18M7 15h3.5"/>',
  stop: '<path d="M8.3 3h7.4L21 8.3v7.4L15.7 21H8.3L3 15.7V8.3z"/><path d="M9 9l6 6M15 9l-6 6"/>',
};

/* The downloads: one light runs through all three. Side by side they are as wide as the page, and on a phone too. */
const POINTS_DOWN = '<path d="M12 5v13M6.5 12.5L12 18l5.5-5.5"/>';
const get = (key, kind) => {
  const needs = t(key === 'mac' ? 'mac.needs' : 'top.first');
  // On a phone there is room for what comes first.
  const under = kind ? needs.split(/[,、，:：]/)[0].trim() : needs;
  return `<section class="get ${key} ${kind}" data-picture="${key}${kind}"><div>${sign(SIGNS[key], kind ? 50 : 42, 1.9)}<p><b>${t(`${key}.title`)}</b><span>${under}</span></p><i>${sign(POINTS_DOWN, 27, 2.4)}</i></div></section>`;
};
const gets = () => ['', 'phone'].flatMap((kind) => ['mac', 'windows', 'linux'].map((key) => get(key, kind))).join('');
/* The AIs that can put Dardo on a computer, over the line that they take: whose it is, and the program that one pastes it into.
 * `ais/` has their signs, each as its owner draws it. That of Grok brings its own ground. */
const ai = (all) => {
  const [, name, program] = all.match(/^(.+) \((.+)\)$/);
  return `<u><i><img src="ais/${name.toLowerCase()}.svg" alt=""></i><b>${name}</b><s>${program}</s></u>`;
};
const ask = (kind) => `<section class="ask ${kind}" data-picture="ais${kind}"><div><p><b>${flows(t('ais.title'))}</b><span>${t('ais.under')}${sign(POINTS_DOWN, 22, 2.6)}</span></p><div>${t('ais.names').split(', ').map(ai).join('')}</div></div></section>`;

/* How it works: three small scenes of one thing, for a wide page and for a phone. */
const HEARS = [18, 34, 50, 28, 42, 22];
const scenes = () => [
  `<div class="heard"><span>${HEARS.map((high, i) => `<i style="height:${high}px;background:${['#58D3FF', '#4BA8FF', '#3F7BFF', '#7C54FF', '#C167E2', '#E874D2'][i]}"></i>`).join('')}</span>${t('home.words')}</div>`,
  `<div class="seen">${svg(204, 112, '0 0 212 116', '<defs><linearGradient id="corners" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#58D3FF"/><stop offset=".5" stop-color="#3F7BFF"/><stop offset="1" stop-color="#9A5BF0"/></linearGradient></defs><path d="M4 28V18A14 14 0 0 1 18 4h12M182 4h12a14 14 0 0 1 14 14v10M208 88v10a14 14 0 0 1-14 14h-12M30 112H18a14 14 0 0 1-14-14V88" stroke="url(#corners)" stroke-width="6" stroke-linecap="round"/>')}
    <b class="tile" style="background:linear-gradient(#5cb6ff,#2f7cf6)">${sign('<rect x="3.5" y="5.5" width="17" height="13" rx="2.5"/><path d="M4 7.5l8 6 8-6"/>', 32, 2)}</b><b class="tile it" style="background:linear-gradient(#ffd968,#f7b52c)">${sign('<path d="M7 8h10M7 12h10M7 16h6"/>', 32, 2.4)}</b><b class="tile" style="background:linear-gradient(#ff9fb9,#ef6f94)">${sign('<rect x="4" y="5.5" width="16" height="14" rx="2.5"/><path d="M4 10h16M8.5 3.8v3M15.5 3.8v3"/>', 32, 2)}</b></div>`,
  `<div class="done"><div><u><i></i><i></i><i></i></u><b>${t('notes.name')}</b><s></s><s style="width:62%"></s></div>${svg(46, 46, '0 0 46 46', '<circle cx="23" cy="23" r="21" fill="#30c558" stroke="var(--bg)" stroke-width="4"/><path d="M14.5 23.5l6 6 11.5-12.5" stroke="#fff" stroke-width="4.2" stroke-linecap="round" stroke-linejoin="round"/>')}</div>`,
];
const step = (which, scene) => `<div class="step3">${scene}<div><h4>${t(`how.${which}`)}</h4><p>${flows(t(`how.${which}.text`))}</p></div></div>`;
const how = (kind) => {
  const [first, second, third] = scenes(), then = `<em>${sign('<path d="M5 12h14M13 6l6 6-6 6"/>', 34, 2.4)}</em>`;
  return `<section class="how ${kind}" data-picture="how${kind}">${step('say', first)}${then}${step('look', second)}${then}${step('do', third)}</section>`;
};

/* What one can say, in large letters: two pictures, that stand beside each other or, on a phone, one below the other. */
const said = (name, all) => `<section class="said" data-picture="${name}">${all.map(([icon, say], i) => {
  const [from, until] = RAINBOW[i + (name === 'saytwo' ? 4 : 0)];
  return `<div><b class="tile" style="background:linear-gradient(145deg,${from},${until})">${sign(SIGNS[icon], 42, 2)}</b><div><h4>${flows(t(`say.${say}`))}</h4><p>${flows(t(`say.${say}.does`))}</p></div></div>`;
}).join('')}</section>`;
const saids = () => said('sayone', [['now', 'now.1'], ['find', 'find.1'], ['write', 'write.2'], ['long', 'long.1']]) + said('saytwo', [['keep', 'keep.2'], ['pay', 'pay.1'], ['again', 'again.1'], ['stop', 'stop.1']]);
/** What stands beside each other is as high as each other. `page.html` calls this once the letters are there. */
const level = () => {
  const [one, two] = ['sayone', 'saytwo'].map((name) => [...document.querySelectorAll(`[data-picture="${name}"] > div`)]);
  one.forEach((row, i) => { row.style.height = two[i].style.height = `${Math.max(row.offsetHeight, two[i].offsetHeight)}px`; });
};

/** What has to stay one line has smaller letters when a language needs more of them. `page.html` calls this once the letters are there. */
const snug = () => {
  const fit = (one, most) => {
    const inside = document.createRange();
    for (inside.selectNodeContents(one); inside.getBoundingClientRect().width > most;) one.style.fontSize = `${parseFloat(getComputedStyle(one).fontSize) - .5}px`;
  };
  for (const words of document.querySelectorAll('.step3 > .heard')) fit(words, words.closest('.phone') ? 156 : 224);
  for (const line of document.querySelectorAll('.get p > *, .ask p > *, .ask u > b, .ask u > s')) fit(line, line.clientWidth);
};

CARDS.push(gets, () => ask('') + ask('phone'), () => how('') + how('phone'), saids);
