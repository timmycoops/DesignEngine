// The app's look (Two sides plan, workstream 1): light by default, dark as a setting, the view's colours read from
// the look in use, and what the view draws readable on its ground in both. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { datesSaid, dayWords, doneWords, dollars, kt, numbered, periodWords, spanWords, timeWords, unitName } from '../src/panels/format.ts';
import { lookNow, onLook, palettes, setLook, view } from '../src/viewport/look.ts';

/** WCAG relative luminance of a 0xRRGGBB colour. */
function luminance(colour) {
  const lin = (c) => {
    const v = c / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin((colour >> 16) & 255) + 0.7152 * lin((colour >> 8) & 255) + 0.0722 * lin(colour & 255);
}
const contrast = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

test('the app starts light when nothing is saved on the machine', () => {
  assert.equal(lookNow(), 'light');
  assert.equal(view.background, palettes.light.background);
  assert.equal(view.ink, palettes.light.ink);
});

test('both looks give every colour the view draws', () => {
  const keys = (p) => [...Object.keys(p), ...Object.keys(p.snap).map((k) => `snap.${k}`)].sort();
  assert.deepEqual(keys(palettes.light), keys(palettes.dark));
  assert.notEqual(palettes.light.background, palettes.dark.background);
  assert.notEqual(palettes.light.ink, palettes.dark.ink);
});

test('what the view draws reads on its ground in both looks', () => {
  for (const [name, p] of Object.entries(palettes)) {
    assert.ok(contrast(p.ink, p.background) >= 7, `${name}: ink on the ground`);
    assert.ok(contrast(p.selected, p.background) >= 2.5, `${name}: the picked gold on the ground`);
    assert.ok(contrast(p.preview, p.background) >= 2.5, `${name}: a string being drawn`);
    assert.ok(contrast(p.sectionGuide, p.sectionGuideUnder) >= 7, `${name}: the section guide over its under-line`);
    for (const [kind, colour] of Object.entries(p.snap)) assert.ok(contrast(colour, p.background) >= 2.5, `${name}: snap to ${kind}`);
  }
});

test('a change of look carries through to the view and tells whoever draws, then back', () => {
  const told = [];
  const stop = onLook((look) => told.push(look));
  setLook('dark');
  assert.equal(lookNow(), 'dark');
  assert.equal(view.background, palettes.dark.background);
  assert.equal(view.snap.vertex, palettes.dark.snap.vertex);
  setLook('dark');
  setLook('light');
  stop();
  setLook('dark');
  assert.deepEqual(told, ['dark', 'light']);
  setLook('light');
  assert.equal(view.selected, palettes.light.selected);
  assert.notEqual(palettes.light.snap, view.snap, 'the palette itself is never handed out to be changed');
});

/** A token of app.css (`oklch(L C H)`) in a look, as 0xRRGGBB, clipped to the screen's colours as a browser does. */
const css = readFileSync(new URL('../src/app.css', import.meta.url), 'utf8');
const rgb = (parts) => parts.reduce((n, v) => n * 256 + Math.round(Math.min(1, Math.max(0, v)) * 255), 0);
function token(look, name) {
  const block = css.slice(css.indexOf(look === 'dark' ? '\n.dark {' : '\n:root {'));
  const found = block.slice(0, block.indexOf('\n}')).match(new RegExp(`--${name}: oklch\\(([\\d.]+) ([\\d.]+) ([\\d.]+)\\)`));
  assert.ok(found, `${look} has --${name}`);
  const [l, c, h] = found.slice(1).map(Number);
  const [a, b] = [c * Math.cos((h * Math.PI) / 180), c * Math.sin((h * Math.PI) / 180)];
  const [x, y, z] = [l + 0.3963377774 * a + 0.2158037573 * b, l - 0.1055613458 * a - 0.0638541728 * b, l - 0.0894841775 * a - 1.291485548 * b].map((v) => v ** 3);
  const lin = [4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z, -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z, -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z];
  return rgb(lin.map((v) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055)));
}
const over = (top, under, share) => rgb([16, 8, 0].map((s) => (((top >> s) & 255) * share + ((under >> s) & 255) * (1 - share)) / 255));

test("the panels' words read as small text in both looks, on the page and on a tint of their own colour", () => {
  for (const look of ['light', 'dark']) {
    const page = token(look, 'background');
    for (const name of ['foreground', 'muted-foreground', 'faint-foreground', 'primary', 'warning', 'ok', 'edited', 'destructive']) {
      const colour = token(look, name);
      assert.ok(contrast(colour, page) >= 4.5, `${look}: ${name} on the page, ${contrast(colour, page).toFixed(2)}`);
      if (!name.endsWith('foreground')) assert.ok(contrast(colour, over(colour, page, 0.15)) >= 4.5, `${look}: ${name} on its own tint, ${contrast(colour, over(colour, page, 0.15)).toFixed(2)}`);
    }
    assert.ok(contrast(token(look, 'primary-foreground'), token(look, 'primary')) >= 4.5, `${look}: a main button's words`);
  }
});

test("every chart starts from the app's own look, its tips with it", () => {
  const chart = readFileSync(new URL('../src/design-system/chart.ts', import.meta.url), 'utf8');
  for (const call of chart.match(/echarts\.init\([^)]*\)/g)) assert.match(call, /CHART_LOOK/);
});

test('a count goes with its word', () => {
  assert.equal(numbered(1, 'unit'), '1 unit');
  assert.equal(numbered(0, 'unit'), '0 units');
  assert.equal(numbered(2000, 'leaf', 'leaves'), '2,000 leaves');
  assert.equal(numbered(1, 'leaf has', 'leaves have'), '1 leaf has');
});

const sources = readdirSync(new URL('../src/', import.meta.url), { recursive: true })
  .map((f) => String(f).replaceAll('\\', '/'))
  .filter((f) => /\.tsx?$/.test(f) && !f.startsWith('bench/'))
  .map((name) => ({ name, text: readFileSync(new URL(`../src/${name}`, import.meta.url), 'utf8') }));

test('words come in four sizes, none under 12 px, on a page or a chart', () => {
  const css = readFileSync(new URL('../src/app.css', import.meta.url), 'utf8');
  assert.match(css, /--text-\*: initial;/, "Tailwind's own sizes are cleared");
  assert.deepEqual([...css.matchAll(/--text-(\w+): (\d+)px;/g)].map((m) => `${m[1]} ${m[2]}`), ['xs 12', 'sm 13', 'base 15', 'lg 18']);
  const found = [];
  for (const { name, text } of sources) {
    for (const m of text.matchAll(/text-\[[\d.]+(px|rem|em)\]|\btext-(\dxl|xl)\b/g)) found.push(`${name}: ${m[0]}`);
    for (const m of text.matchAll(/font-?[sS]ize(?::|=)\s*[{"']*([\d.]+)/g)) if (!['12', '13', '15', '18'].includes(m[1])) found.push(`${name}: ${m[0]}`);
  }
  assert.deepEqual(found, []);
});

test('a date is written one way, by format.ts and nowhere else', () => {
  assert.equal(dayWords('2027-05-31 20:00'), '31 May 2027');
  assert.equal(dayWords(Date.UTC(2027, 5, 1)), '1 Jun 2027', 'June is Jun, as on the charts');
  assert.equal(dayWords('2027-09-16', false), '16 Sep');
  assert.equal(dayWords('not dug'), 'not dug');
  assert.equal(dayWords(''), '');
  assert.equal(timeWords('2027-05-31 20:00'), '31 May 2027 20:00');
  assert.equal(timeWords('2027-05-31'), '31 May 2027');
  assert.equal(spanWords('2027-01-03 06:00', '2027-01-09'), '3 to 9 Jan 2027');
  assert.equal(spanWords('2027-01-28', '2027-02-03'), '28 Jan to 3 Feb 2027');
  assert.equal(spanWords('2027-12-28', '2028-01-03'), '28 Dec 2027 to 3 Jan 2028');
  assert.equal(spanWords('2027-01-03 06:00', '2027-01-03 18:00'), '3 Jan 2027');
  assert.equal(periodWords('2027-01'), 'Jan 2027');
  assert.equal(periodWords('2027 Q2'), 'Q2 2027');
  assert.equal(periodWords('2027-01-01 06:00'), '1 Jan 2027 06:00', 'a shift');
  assert.equal(periodWords('2027-01-01'), '1 Jan 2027', 'a day');
  assert.equal(periodWords('2027'), '2027');
  assert.equal(periodWords('Budget 2027-01'), 'Budget 2027-01', 'a name of its own');
  assert.equal(datesSaid('Base: 96 tasks, 2027-01-01 00:00 to 2027-09-16 08:24 (3 ms)'), 'Base: 96 tasks, 1 Jan 2027 00:00 to 16 Sep 2027 08:24 (3 ms)');
  assert.equal(datesSaid('ran 2026-12-31 02:38 UTC'), `ran ${doneWords(Date.UTC(2026, 11, 31, 2, 38), true)}`, "by this machine's clock");
  assert.equal(datesSaid('2027-02 Waste dig'), 'Feb 2027 Waste dig');
  assert.equal(datesSaid('Survey 2026-12-31 lowered to 2027-03-31', ['Survey 2026-12-31']), 'Survey 2026-12-31 lowered to 31 Mar 2027', 'a name keeps its date');
  for (const w of ['PIT-2027-01-A', 'blocks 1010-20', '1200-1300 m', 'RL 2015-13']) assert.equal(datesSaid(w), w, 'not a date');
  assert.equal(doneWords(new Date(2026, 11, 31, 9, 5).getTime(), true), '31 Dec 2026 09:05');
  const found = sources.filter(({ name, text }) => name !== 'panels/format.ts' && /toLocaleDateString|Intl\.DateTimeFormat/.test(text)).map(({ name }) => name);
  assert.deepEqual(found, []);
});

test('tonnes, volumes and money are written one way', () => {
  assert.equal(unitName('m3'), 'm³');
  assert.equal(unitName('t/m3'), 't/m³');
  assert.equal(unitName('bcm'), 'BCM');
  assert.equal(unitName('bcm/t'), 'BCM/t');
  assert.equal(unitName('t'), 't');
  assert.equal(kt(950), '950 t');
  assert.equal(kt(3_400), '3.4 kt');
  assert.equal(kt(38_400), '38 kt');
  assert.equal(dollars(-950), '−$950');
  assert.equal(dollars(3_400_000), '$3.4 M');
  const found = sources.filter(({ text }) => /\.toLocaleString\((\)|undefined)/.test(text)).map(({ name }) => name);
  assert.deepEqual(found, [], "a number is written the site's way, whatever Windows is set to");
});

// ---- Shared parts (decision 0146) ----------------------------------------------------------------------------------

const outside = (own) => sources.filter(({ name }) => !own.some((o) => name.startsWith(o)));

test("a page's charts are made of the shared parts, none its own", () => {
  const own = /echarts\.init\(|\b(axisLabel|splitLine|nameTextStyle): \{ (color: ink\.muted, )?(fontSize|color: (muted|'))|getPropertyValue\('--/;
  const found = outside(['design-system/', 'viewport/']).filter(({ text }) => own.test(text)).map(({ name }) => name);
  assert.deepEqual(found, [], 'draw it with useChart, and take its axes from design-system/chart');
});

test("a page's cards, heads and key figures come from the kit, none its own", () => {
  const card = /<section[^>]*\bborder border-border\b/;
  const head = /<h2[^>]*text-base font-bold/;
  const figure = /text-lg font-semibold/;
  const found = outside(['design-system/']).flatMap(({ name, text }) => [card, head, figure].filter((r) => r.test(text)).map((r) => `${name}: ${text.match(r)[0].slice(0, 90)}`));
  assert.deepEqual(found, [], "use the kit's Card, PageHead and Figure");
});
