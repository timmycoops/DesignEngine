// Right-click on the table (decision 0121, decision 8), run at the end of `--fields` on the demo's Base table: a field's
// menu sorts the nodes across by it and puts them back, hides it and its folder's menu shows it again; a heading's menu
// opens its balance; the tree's menu opens and Esc closes it; the tree walked by the arrow keys; a level's menu in the
// Levels sheet. Prints counts and labels of menu lines only.
import { tablePart } from './tablePart';
import { closeSheet, lookOf, setLook } from '../panels/tableLook';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
async function until<T>(get: () => T | null | undefined | false, ms = 10_000): Promise<T | null> {
  for (let k = 0; k < ms / 100; k++) {
    const got = get();
    if (got) return got;
    await wait(100);
  }
  return null;
}

type Expect = (what: string, ok: boolean, detail?: unknown) => void;

const menu = () => document.querySelector<HTMLElement>('[data-slot="right-click-menu"]');
const lines = () => [...(menu()?.querySelectorAll<HTMLElement>('[data-slot="right-click-line"]') ?? [])].map((l) => l.dataset.line ?? '');
/** A right-click on an element, at its middle, as a mouse does. */
async function rightClick(el: Element | null | undefined) {
  if (!el) return null;
  const at = el.getBoundingClientRect();
  el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2, clientX: at.left + Math.min(20, at.width / 2), clientY: at.top + at.height / 2 }));
  return until(menu, 3_000);
}
async function choose(label: string) {
  const line = [...(menu()?.querySelectorAll<HTMLElement>('[data-slot="right-click-line"]') ?? [])].find((l) => l.dataset.line === label);
  line?.click();
  await until(() => !menu(), 3_000);
  await wait(300);
  return !!line;
}
async function escape() {
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  return !!(await until(() => !menu(), 3_000));
}
/** A cell's number as shown: a dash is nothing there. */
const numberIn = (text: string) => {
  const t = text.replace(/,/g, '').trim();
  if (t === '' || t === '–') return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
};

export async function checkRightClick(table: string, within: string, expect: Expect, picture: ((name: string) => Promise<void>) | null) {
  const panel = () => document.querySelector<HTMLElement>(within);
  closeSheet(table);
  setLook(table, { show: 'breakdown', node: [], across: 'leaves', sort: null, hidden: [] });
  const breakdown = await until(() => panel()?.querySelector('[data-slot="reserves-breakdown"] tr[data-field]'));
  expect('right-click: the Breakdown shows', !!breakdown);
  if (!breakdown) return;
  // A tonnage the nodes across differ by.
  const rowOf = (key: string) => panel()?.querySelector<HTMLElement>(`[data-slot="reserves-breakdown"] tr[data-field="${CSS.escape(key)}"]`) ?? null;
  const key = [...(panel()?.querySelectorAll<HTMLElement>('[data-slot="reserves-breakdown"] tr[data-field]') ?? [])].map((r) => r.dataset.field ?? '').find((k) => /\\tonnes$/.test(k)) ?? '';

  // A field's menu: sorted largest first, the nodes across following; then back to the table's order.
  const opened = await rightClick(rowOf(key)?.querySelector('td'));
  const fieldLines = lines();
  expect("a field's right-click opens its menu", opened?.dataset.menu === 'field' && fieldLines.includes('Sort the nodes across by it, largest first') && fieldLines.includes('Its rule and basis…'), { lines: fieldLines.length });
  await picture?.('right-click-field');
  await choose('Sort the nodes across by it, largest first');
  await until(() => lookOf(table).sort?.field === key, 3_000);
  await wait(500);
  const values = [...(rowOf(key)?.querySelectorAll<HTMLElement>('td[data-node]') ?? [])].filter((td) => td.dataset.node !== JSON.stringify([])).map((td) => numberIn(td.textContent ?? ''));
  const numbers = values.filter((v): v is number => v !== null);
  const falling = numbers.every((v, i) => i === 0 || v <= numbers[i - 1]);
  expect('Sort largest first puts the nodes across in that order', lookOf(table).sort?.down === true && numbers.length > 1 && falling, { nodes: values.length, falling });
  await rightClick(rowOf(key)?.querySelector('td'));
  await choose("The nodes in the table's order");
  expect("and back to the table's order", lookOf(table).sort === null);

  // Hidden, then shown again from its folder's menu.
  await rightClick(rowOf(key)?.querySelector('td'));
  await choose('Hide it');
  const gone = await until(() => !rowOf(key), 3_000);
  expect('Hide it takes the field off the table', !!gone && lookOf(table).hidden.includes(key));
  const folderKey = key.split('\\').slice(0, -1).join('\\');
  const folderRow = panel()?.querySelector(`[data-slot="reserves-breakdown"] tr[data-folder="${CSS.escape(folderKey)}"]`);
  const folderMenu = await rightClick(folderRow?.querySelector('td'));
  const show = lines().find((l) => l.startsWith('Show its hidden fields'));
  expect("its folder's menu offers its hidden field back", folderMenu?.dataset.menu === 'folder' && show === 'Show its hidden fields (1)', { show });
  if (show) await choose(show);
  else await escape();
  expect('and shows it again', !!(await until(() => rowOf(key), 3_000)) && lookOf(table).hidden.length === 0);

  // A heading's menu: its balance.
  const heading = panel()?.querySelector<HTMLElement>('[data-slot="reserves-breakdown"] th[data-node]:not([data-total])');
  const path = JSON.parse(heading?.dataset.node ?? '[]') as string[];
  const nodeMenu = await rightClick(heading);
  const nodeLines = lines();
  expect("a heading's right-click opens its node's menu", nodeMenu?.dataset.menu === 'node' && nodeLines.includes('Copy its key') && nodeLines.includes('Select its solids'), { lines: nodeLines.length });
  await choose('Its balance');
  expect('Its balance shows that node balanced', lookOf(table).show === 'balance' && JSON.stringify(lookOf(table).node) === JSON.stringify(path), { node: path.length });
  setLook(table, { show: 'breakdown', node: [] });
  await wait(500);

  // The tree: its menu, Esc closes it; the arrow keys walk it.
  const treeRow = await until(() => panel()?.querySelector<HTMLElement>('[data-slot="reserves-node"][aria-selected="true"]'));
  const treeMenu = await rightClick(treeRow);
  expect("a tree node's right-click opens its menu, Esc closes it", treeMenu?.dataset.menu === 'node' && (await escape()));
  treeRow?.focus();
  treeRow?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
  await wait(200);
  const moved = document.activeElement as HTMLElement | null;
  expect('the down arrow goes to the next node in the tree', moved !== treeRow && moved?.getAttribute('role') === 'treeitem', { at: moved?.dataset.path?.split(' > ').length ?? null });

  // A level's menu in the Levels sheet.
  tablePart(table, '[data-slot="open-levels"]')?.click();
  const level = await until(() => document.querySelector('[data-slot="table-sheet"] [data-slot="levels-table"] [data-level]'));
  const levelMenu = await rightClick(level);
  const levelLines = lines();
  expect("a level's right-click opens its menu", levelMenu?.dataset.menu === 'level' && levelLines.includes('Move down') && levelLines.some((l) => l.startsWith('Make it ')), { lines: levelLines.length });
  await picture?.('right-click-level');
  await escape();
  closeSheet(table);
}
