// The charts. They have no ground of their own: the page shows through. They are narrow, so that a phone shows them large.
/** One bar, with its value behind it. `share`: how much of the room for a bar it takes. */
const bar = (share, value, isOurs, high) => `<div class="bar1"><i class="${isOurs ? 'ours' : ''}" style="width:max(9px, calc(${share} * (100% - var(--value))));height:${high}px"></i><b class="${isOurs ? 'ours' : ''}">${value}</b></div>`;
const chart = (key, inner, title = '') => `<section class="chart" data-picture="${key}">${title && `<h4>${title}</h4>`}${inner}</section>`;
/** Bars with who each of them is before it. */
const beside = (rows) => `<div class="beside">${rows.map(([who, share, value], i) => `<span class="${i ? '' : 'ours'}">${who}</span>${bar(share, value, !i, 28)}`).join('')}</div>`;

const hours = () => chart('hours', beside([[168, 0], [25, 500], [10, 200], [5, 100]].map(([much, price]) =>
  [price ? t('compare.hours.skydive').replace('{price}', price) : t('compare.hours.dardo'), much / 168, number(much)])), t('compare.hours'));

// Seconds from the last word to the moment when Dardo says that it is done: the median of the tries. All of them are in BENCHMARKS.md.
const JOBS = [['scroll', .4], ['message', 1.5], ['sudoku', 9.3], ['buy', 12.1], ['creators', 14.6]];
const jobs = () => chart('jobs', JOBS.map(([key, after]) => `<div class="job"><p>${t(`jobs.${key}`)}</p>${bar(after / 14.6, `${number(after, 1)} s`, true, 20)}</div>`).join(''));

// Of 14 small orders, three times each: how many came out right. Each of them is in BENCHMARKS.md.
const race = () => chart('race', beside([['Dardo', 42], ['Glide', 20]].map(([who, right]) => [who, right / 42, t('race.of').replace('{right}', right)])), t('race.right'));

/** The longest bar of a chart leaves room for its value, in every language. `page.html` calls this once the letters are there. */
const roomy = () => {
  for (const one of document.querySelectorAll('.chart')) one.style.setProperty('--value', `${16 + Math.max(...[...one.querySelectorAll('.bar1 b')].map((value) => value.offsetWidth))}px`);
};

CARDS.push(hours, jobs, race);
