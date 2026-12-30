// The app's look (Two sides plan, workstream 1): light by default, dark as a setting, the view's colours read from
// the look in use, and what the view draws readable on its ground in both. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { numbered } from '../src/panels/format.ts';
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
  const folder = new URL('../src/panels/', import.meta.url);
  for (const name of readdirSync(folder)) {
    if (!/\.tsx?$/.test(name)) continue;
    for (const call of readFileSync(new URL(name, folder), 'utf8').match(/echarts\.init\([^)]*\)/g) ?? []) assert.match(call, /CHART_LOOK/, name);
  }
});

test('a count goes with its word', () => {
  assert.equal(numbered(1, 'unit'), '1 unit');
  assert.equal(numbered(0, 'unit'), '0 units');
  assert.equal(numbered(2000, 'leaf', 'leaves'), '2,000 leaves');
  assert.equal(numbered(1, 'leaf has', 'leaves have'), '1 leaf has');
});
