/* The card of the long task, at any moment of it: `film.html` draws many of them at once, and `film.sh` makes one moving
 * picture of those. Nothing moves by itself here, so that each time looks the same. */
const share = (from, until, now) => Math.min(1, Math.max(0, (now - from) / (until - from)));
const out = (x) => 1 - (1 - x) ** 3, both = (x) => (x < .5 ? 4 * x ** 3 : 1 - (2 - 2 * x) ** 3 / 2);
/** Comes in 380 ms, and goes in 260. */
const there = (from, until, now) => out(share(from, from + 380, now)) * (1 - share(until, until + 260, now));

/** When each task is done, and when the picture begins anew. */
const DONE = [2700, 5000, 7900], ENDS = 10400;
/** Where the arrow goes, and when it is there. */
const WAY = [['rest', 0], ['rest', 1300], ['bill', 2100], ['bill', 3100], ['printing', 3900], ['printing', 5900], ['send', 6700], ['send', 7700], ['rest', 8600]];

/** A window that comes up a little, and goes the same way. */
const comes = (seen, inner) => `<div style="opacity:${seen};transform:translateY(${26 * (1 - seen)}px)">${inner}</div>`;
const bill = (seen) => comes(seen, app(t('mail.name'), [84, 452, 340, 236], `<div class="inside" style="padding-top:14px"><h3>${t('sheet.printing')}</h3><div class="line" style="border:0;height:88px;font-size:27px"><span style="color:var(--dim)">${t('shop.total')}</span><b style="font-size:31px;position:relative">482<i data-id="bill" style="position:absolute;left:88%;top:80%"></i></b></div></div>`));
const toAna = (seen, sent) => comes(seen, app('Ana', [84, 452, 340, 236], `<div class="inside" style="padding:18px 20px;height:184px;display:flex;flex-direction:column;justify-content:flex-end;gap:14px">
  <div class="bubble" style="background:var(--blue);color:#fff;align-self:flex-end;max-width:none;white-space:nowrap;opacity:${sent};transform:translateY(${40 * (1 - sent)}px)">${t('sheet.name')}</div>
  <div style="display:flex;gap:12px"><div style="flex:1;height:54px;border-radius:27px;background:var(--soft);padding:0 22px;line-height:54px;font-size:21px;white-space:nowrap;overflow:hidden">${sent ? '' : t('sheet.name')}</div>
  <div data-id="send" style="width:54px;height:54px;border-radius:50%;background:var(--blue);display:grid;place-items:center">${svg(28, 28, '0 0 24 24', '<path d="M12 19V5M6 11l6-6 6 6" stroke="#fff" stroke-width="2.400" stroke-linecap="round" stroke-linejoin="round"/>')}</div></div></div>`));

const moment = (now) => {
  const done = DONE.filter((at) => now >= at).length, began = DONE[done - 1] ?? -1e9;
  // It waits until the task is crossed off, and then goes on.
  const goes = both(share(began + 200, began + 660, now)), far = (count) => (count === 0 ? .5 : count === 3 ? 3 : count + .5) / 3;
  const all = done ? far(done - 1) + (far(done) - far(done - 1)) * goes : far(0) * out(share(500, 1000, now));
  const tasks = ['one', 'two', 'three'].map((name, i) => {
    const state = i < done ? 'done' : i === done && (done === 0 || now >= began + 260) ? 'now' : '';
    return [state, t('list.' + name), i < done ? out(share(DONE[i], DONE[i] + 240, now)) : 0];
  });
  const typed = '482'.slice(0, Math.max(0, Math.floor((now - 4100) / 130)));
  const step = t('list.step').replace('2', Math.min(3, now >= began + 260 ? done + 1 : Math.max(1, done)));
  const seen = out(share(100, 500, now)) * (1 - share(ENDS - 300, ENDS, now));
  return `<section class="card" data-picture="${now}"><h2><span>${t('list.title')}</span></h2>${budget(now < ENDS - 300 ? typed : '')}${bill(there(900, 3000, now))}${toAna(there(5300, 8200, now), out(share(7100, 7340, now)))}
    ${work(470, 292, t('sheet.name'), step, tasks, { share: all, out: out(share(480, 980, now)), seen })}
    <div class="at" data-id="rest" style="left:350px;top:590px"></div><div class="at" data-now="${now}">${arrow(49, 46)}${pointer(0, 0)}</div></section>`;
};
/** Puts the arrow where it is on its way. After `settle`. */
const fly = () => {
  for (const one of document.querySelectorAll('[data-now]')) {
    const now = Number(one.dataset.now), all = one.closest('.card').getBoundingClientRect();
    const next = Math.max(1, WAY.findIndex(([, at]) => at > now)), [from, until] = [WAY[next - 1], WAY[next] ?? WAY.at(-1)];
    const [a, b] = [from, until].map(([name]) => {
      const its = one.closest('.card').querySelector(`[data-id="${name}"]`).getBoundingClientRect();
      return [its.left - all.left + its.width / 2, its.top - all.top + its.height / 2];
    });
    const far = both(share(from[1], until[1], now)), up = Math.sin(Math.PI * far) * Math.hypot(b[0] - a[0], b[1] - a[1]) * .16;
    one.style.left = `${a[0] + (b[0] - a[0]) * far}px`;
    one.style.top = `${a[1] + (b[1] - a[1]) * far - up}px`;
  }
};
