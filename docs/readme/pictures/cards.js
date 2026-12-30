// The pictures, one for each thing that Dardo can do. The titles and all the words come from the language.
/** `kind`: `half` for two beside each other, with a line below the title. */
const card = (key, inner, kind = '') => `<section class="card ${kind}" data-picture="${key}"><h2><span>${t(key + '.title')}</span></h2>${kind === 'half' ? `<p><span>${strong(t(key + '.text'))}</span></p>` : ''}${inner}</section>`;
const rows = (cells, columns) => `<div class="cells" style="grid-template-columns:${columns}">${cells.join('')}</div>`;

/** `typed`: what stands in the one cell so far. */
const budget = (typed = '482') => {
  const cell = (text, kind = '') => `<div class="${kind}">${text}</div>`;
  const line = (name, a, b, kind = '') => [cell(name, kind), cell(a, 'number ' + kind), cell(b, 'number ' + kind)];
  const lines = [line('', t('sheet.january'), t('sheet.february'), 'head'), line(t('sheet.rent'), number(1200), number(1200)), line(t('sheet.printing'), '482', '310', ''), line(t('sheet.travel'), '640', '525'), line(t('sheet.photos'), '350', '350')];
  lines[2][1] = `<div class="number lit" data-id="printing">${typed}</div>`;
  return app(t('sheet.name'), [40, 244, 640, 540], rows(lines.flat(), '1.05fr .85fr 1.2fr'));
};
const chat = ([x, y, wide, high], typed, sent) => app(t('chat.name'), [x, y, wide, high], `<div style="display:flex;flex-direction:column;justify-content:flex-end;gap:12px;height:${high - 52}px;padding:0 30px 26px">
  <div class="bubble">${t('chat.close')}</div>${sent ? `<div class="bubble" style="background:var(--blue);color:#fff;align-self:flex-end">${sent}</div>` : ''}
  <div style="display:flex;gap:14px;margin-top:8px"><div style="flex:1;height:62px;border-radius:31px;background:var(--soft);padding:0 26px;line-height:62px;font-size:24px;white-space:nowrap;overflow:hidden">${typed}<span class="caret"></span></div>
  <div style="width:62px;height:62px;border-radius:50%;background:var(--blue);display:grid;place-items:center">${svg(32, 32, '0 0 24 24', '<path d="M12 19V5M6 11l6-6 6 6" stroke="#fff" stroke-width="2.200" stroke-linecap="round" stroke-linejoin="round"/>')}</div></div></div>`);

/** Dardo's own window, as its own code draws it. A language that it is not written in sees the English one. */
const itself = () => `<img class="itself" src="window/${language}-${look}.webp" onerror="this.onerror = null; this.src = 'window/en-${look}.webp'">`;

/** What it asks before it pays, as its own code draws it: the example `payments` of mac/stage, `readme`. Its arrow
 * points at the button. `TIMES`: how large it is here. */
const TIMES = .95;
const pays = () => `<div class="at" data-to="pay"><img style="position:absolute;left:${-54 * TIMES + 30}px;top:${-46 * TIMES + 12}px;width:${480 * TIMES}px" src="window/pay-${language}-${look}.webp"></div>`;
const shop = () => app(t('shop.name'), [60, 306, 600, 480], `<div class="inside" style="padding-top:14px"><div style="display:flex;justify-content:space-between;align-items:center;font-size:24px;white-space:nowrap">
    <span class="button" data-id="pay">${t('shop.pay')}</span><span>${t('shop.total')} <b style="font-size:29px;margin-left:12px">${t('shop.price')}</b></span></div></div>`) + pays();

const CARDS = [
  () => card('list', budget() + work(470, 292, t('sheet.name'), t('list.step'), [['done', t('list.one')], ['now', t('list.two')], ['', t('list.three')]]) + dardo('printing')),

  () => card('write', chat([50, 436, 620, 246], t('write.typed')) + dardo(64, 310, hears(t('write.heard'), Number(t('write.sure')))), 'half'),

  () => card('mouse', app(t('form.name'), [170, 306, 500, 230], `<div class="inside" style="padding-top:14px"><div class="field"><span>${t('form.who')}</span>Laura Vidal</div><div class="field"><span>${t('form.people')}</span>12<span class="caret" data-id="people"></span></div></div>`)
    + dardo('people', [-16, -20], says(t('mouse.says')), { alone: true }) + app(t('notes.name'), [40, 552, 500, 300], `<div class="inside" style="padding-top:18px"><h3>${t('notes.title')}</h3><p style="margin-top:4px">${t('notes.text')}<span class="caret" style="background:#e0a200"></span></p></div>`) + pointer(474, 634), 'half'),

  () => card('cancel', app(t('mail.new'), [60, 296, 600, 490], `<div class="inside" style="padding-top:2px"><div class="field"><span>${t('mail.to')}</span>Ana Torres</div><div class="field"><span>${t('mail.subject')}</span>${t('mail.budget')}</div><p style="margin:11px 0 14px">${t('mail.text').replace('<br>', ' ')}</p><span class="button" data-id="send">${t('mail.send')}</span></div>`) + dardo('send', [-7, -13], stops(t('cancel.says'))), 'half'),

  () => card('pay', shop(), 'half'),

  () => card('where', app(t('settings.name'), [50, 316, 620, 316], `<div class="inside" style="padding-top:14px">${[['settings.sleep', 'on'], ['settings.bright', ''], ['settings.night', '', 'night']].map(([key, on, id]) => `<div class="line" style="height:78px${id ? ';border:0' : ''}"><span>${t(key)}</span><span class="switch ${on}"${id ? ` data-id="${id}"` : ''}></span></div>`).join('')}</div>`) + ring('night', 108, 74) + dardo(424, 566, says(t('where.says'))), 'half'),

  () => card('home', `<div class="glass" style="left:44px;right:44px;top:336px;height:300px;border-radius:44px"></div>
    <div class="at" style="left:64px;top:370px;width:250px;text-align:center;color:var(--title);font:600 28px/36px var(--letters)"><div style="height:130px;display:grid;place-items:center">${svg(190, 100, '0 0 210 110', [24, 52, 88, 104, 66, 40, 78, 96, 58, 30].map((high, i) => `<rect x="${i * 21}" y="${55 - high / 2}" width="11" height="${high}" rx="5.500" fill="${['#58D3FF', '#52BEFF', '#4BA8FF', '#4592FF', '#3F7BFF', '#5D68FF', '#7C54FF', '#9A5BF0', '#C167E2', '#E874D2'][i]}"/>`).join(''))}</div>${t('home.voice')}</div>
    <div class="at" style="left:64px;top:550px;width:250px;text-align:center;color:var(--quiet);font:500 24px/30px var(--letters)">${t('home.stays')}</div>
    <div class="at" style="left:326px;top:414px">${svg(64, 43, '0 0 72 48', '<path d="M4 24h60M46 6l20 18-20 18" stroke="#6d86ff" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>')}</div>
    <div class="at" style="left:400px;top:370px;width:260px;text-align:center;color:var(--title);font:600 28px/36px var(--letters)"><div style="height:130px;display:grid;place-items:center"><span style="background:var(--button);border-radius:22px;padding:14px 22px;font-size:27px;white-space:nowrap">${t('home.words')}</span></div>${t('home.written')}</div>
    <div class="at" style="left:400px;top:550px;width:260px;text-align:center;color:var(--quiet);font:500 24px/30px var(--letters)">${t('home.goes')}</div>`, 'half'),

  () => card('word', app(t('mail.name'), [110, 400, 580, 420], `<div class="inside">${[['Ana', 'mail.first', '#ef87a2'], ['Pablo', 'mail.second', '#e0a35d'], ['Laura', 'mail.third', '#a08af0']].map(([who, key, colour]) => `<div style="display:flex;gap:18px;align-items:center;height:100px;border-bottom:1px solid var(--line)"><span style="width:58px;height:58px;border-radius:50%;background:${colour};color:#fff;font-weight:700;font-size:26px;display:grid;place-items:center">${who[0]}</span><div><b style="font-size:27px;line-height:34px;display:block">${who}</b><span style="font-size:23px;line-height:31px;color:var(--dim)">${t(key)}</span></div></div>`).join('')}</div>`) + `<div class="glass pill" style="left:50px;top:310px;height:96px;border-radius:48px;padding:0 42px;font-size:48px;font-weight:600">${t('word.short')}<i data-id="after" style="position:absolute;right:-6px;top:70px"></i></div>` + dardo('after', null, says(t('word.says'))), 'half'),

  () => card('window', itself()),
];

const logo = () => `<section class="logo" data-picture="logo">${svg(150, 150, '1.6 1.6 26.6 26.6', `<defs><linearGradient id="logo" x1="2.8" y1="2.8" x2="23.8" y2="23.8" gradientUnits="userSpaceOnUse">${LIGHT.map((colour, i) => `<stop offset="${i / 4}" stop-color="${colour}"/>`).join('')}</linearGradient></defs><path d="${BODY}" fill="url(#logo)"/><path d="${NEEDLE}" fill="${look === 'dark' ? '#0d1117' : '#fff'}"/>`)}<b>Dardo</b></section>`;
CARDS.unshift(logo);
