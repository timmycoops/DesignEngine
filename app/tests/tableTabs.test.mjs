// The Tables side as a dock of tabs (decision 0117, decision 4; the Build a table plan's workstream 2d).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { HOME_TAB, tabOf, tableOfTab } from '../src/panels/tableTabs.ts';
import { followSaid, sameNodeIn } from '../src/panels/reservesTable.ts';
import { caseOpen, closeTab, forgetPick, homeNow, itemNow, onPickNode, openHome, openHomeTab, openItem, paramOf, pickedNodeNow, pickNode, resetItems, setTableView, setTabs, showParam, tableViewNow, tableViewOf, tabsNow } from '../src/workspace/tablesSide.ts';

test('a table opened from the list opens in a tab of its own; opened again, its tab comes to the front', () => {
  resetItems();
  assert.deepEqual(tabsNow(), [], 'only the Tables tab at first');
  openItem('case', 'base');
  openItem('case', 'c50');
  assert.deepEqual(tabsNow(), ['base', 'c50'], 'a tab a table, in the order opened');
  assert.deepEqual(itemNow(), { section: 'case', id: 'c50' });
  openItem('case', 'base');
  assert.deepEqual(tabsNow(), ['base', 'c50'], 'opened again: no second tab');
  assert.deepEqual(itemNow(), { section: 'case', id: 'base' }, 'its tab in front');
  assert.equal(caseOpen(), 'base', 'the table in front is the one the top row runs');
  resetItems();
});

test('each tab keeps its own view and parameters', () => {
  resetItems();
  openItem('case', 'base');
  setTableView('ranges');
  showParam('resb');
  openItem('case', 'c50');
  assert.equal(tableViewNow(), 'grid', 'a table opens on its grid, whatever another shows');
  setTableView('build');
  assert.equal(tableViewOf('base'), 'parameters', "base kept what it showed (its Parameters, asked for last)");
  assert.equal(paramOf('base'), 'resb');
  assert.equal(paramOf('c50'), null);
  setTableView('grid', 'base');
  assert.equal(tableViewOf('base'), 'grid', 'a tab not in front can be switched by name');
  assert.equal(tableViewNow(), 'build', 'the table in front unchanged');
  resetItems();
});

test('the Tables tab keeps its page while a table is in front; ‹ All tables brings it to the front screen', () => {
  resetItems();
  openItem('dataflows', 'res');
  openItem('case', 'base');
  assert.deepEqual(homeNow(), { section: 'dataflows', id: 'res' }, 'the Library stays on the Tables tab');
  openHomeTab();
  assert.deepEqual(itemNow(), { section: 'dataflows', id: 'res' }, 'the Tables tab picked: the page it showed');
  assert.deepEqual(tabsNow(), ['base'], "the table's tab stays open");
  assert.equal(caseOpen(), 'base', 'the top row runs the table last in front');
  openItem('case', 'base');
  openHome();
  assert.deepEqual(itemNow(), { section: 'home', id: null }, '‹ All tables: the front screen');
  assert.deepEqual(tabsNow(), ['base']);
  resetItems();
});

test('a tab closed: the next to its right in front, or the one before it, or the Tables tab', () => {
  resetItems();
  openItem('schedule');
  for (const t of ['a', 'b', 'c']) openItem('case', t);
  openItem('case', 'b');
  closeTab('b');
  assert.deepEqual(tabsNow(), ['a', 'c']);
  assert.deepEqual(itemNow(), { section: 'case', id: 'c' }, 'the next to its right');
  closeTab('c');
  assert.deepEqual(itemNow(), { section: 'case', id: 'a' }, 'the last closed: the one before it');
  closeTab('a');
  assert.deepEqual(itemNow(), { section: 'schedule', id: null }, 'none left: the Tables tab, on the page it showed');
  assert.equal(caseOpen(), null);
  closeTab('gone');
  assert.deepEqual(tabsNow(), []);
  resetItems();
});

test("a tab not in front closed leaves the one in front; the project's kept tabs laid out again", () => {
  resetItems();
  openItem('case', 'a');
  openItem('case', 'b');
  closeTab('a');
  assert.deepEqual(itemNow(), { section: 'case', id: 'b' });
  setTabs(['x', 'y'], 'y');
  assert.deepEqual(tabsNow(), ['x', 'y']);
  assert.deepEqual(itemNow(), { section: 'case', id: 'y' }, 'the tab the project kept in front');
  assert.equal(caseOpen(), 'y');
  setTabs([], null);
  assert.deepEqual(itemNow(), { section: 'home', id: null }, 'a project with no tabs kept: the Tables tab');
  assert.equal(caseOpen(), null);
  resetItems();
});

test("a tab is named for its table; the Tables tab isn't a table's", () => {
  assert.equal(tableOfTab(tabOf('3f2a')), '3f2a');
  assert.equal(tableOfTab(HOME_TAB), null);
  assert.equal(tableOfTab('table:'), null);
});

test('a block picked in one table is told to every other, by its node key, once a pick', () => {
  resetItems();
  let told = 0;
  const stop = onPickNode(() => told++);
  pickNode('base', ['strip', 'block', 'seam'], []);
  assert.equal(pickedNodeNow(), null, 'the whole table is no pick');
  pickNode('base', ['strip', 'block', 'seam'], ['S3', 'B7', 'GL']);
  pickNode('base', ['strip', 'block', 'seam'], ['S3', 'B7', 'GL']);
  assert.equal(told, 2, 'the same block picked again is told again');
  assert.deepEqual(pickedNodeNow()?.path, ['S3', 'B7', 'GL']);
  stop();
  forgetPick();
  assert.equal(pickedNodeNow(), null, 'another project open: no pick carried over');
});

test('the same node in another table: by level names, top down, as deep as its tree holds it', () => {
  const node = (path, children = []) => ({ path, children });
  const tree = node([], [node(['S3'], [node(['S3', 'B7'], [node(['S3', 'B7', 'GL'])]), node(['S3', 'B8'])]), node(['S4'])]);
  const picked = { levels: ['Strip', 'Block', 'Seam'], path: ['S3', 'B7', 'GL'] };
  assert.deepEqual(sameNodeIn(tree, ['strip', 'block', 'seam'], picked), ['S3', 'B7', 'GL'], 'the same levels, case aside: the same leaf');
  assert.deepEqual(sameNodeIn(tree, ['strip', 'block'], picked), ['S3', 'B7'], 'fewer levels: the block');
  assert.deepEqual(sameNodeIn(tree, ['strip', 'block', 'seam'], { levels: picked.levels, path: ['S3', 'B9', 'GL'] }), ['S3'], 'a block this table has not: its strip');
  assert.equal(sameNodeIn(tree, ['pit', 'strip'], picked), null, 'its top level not picked: nothing shared');
  assert.equal(sameNodeIn(tree, ['strip'], { levels: picked.levels, path: ['S9'] }), null, 'a strip this table has not');
  assert.equal(sameNodeIn(null, ['strip'], picked), null);
});

test('a table without the node picked in another says so, and where it stands instead', () => {
  const node = (path, children = []) => ({ path, children });
  const tree = node([], [node(['S3'], [node(['S3', 'B7'], [node(['S3', 'B7', 'GL'])]), node(['S3', 'B8'])]), node(['S4'])]);
  const levels = ['strip', 'block', 'seam'];
  const picked = { levels: ['Strip', 'Block', 'Seam'], path: ['S3', 'B7', 'GL'] };
  const said = (p, l = levels) => followSaid(l, p, sameNodeIn(tree, l, p));
  assert.equal(said(picked), null, 'the node held: nothing said');
  assert.equal(said(picked, ['strip', 'block']), null, 'fewer levels here, every one held: nothing said');
  assert.equal(said({ levels: picked.levels, path: ['S3'] }), null, 'a strip picked and held');
  assert.equal(said({ levels: picked.levels, path: ['S3', 'B9', 'GL'] }), 'Follow the pick: no block B9 under S3 in this table, so it shows S3');
  assert.equal(said({ levels: picked.levels, path: ['S3', 'B7', 'TR'] }), 'Follow the pick: no seam TR under S3 › B7 in this table, so it shows S3 › B7');
  assert.equal(said({ levels: picked.levels, path: ['S9', 'B1'] }), 'Follow the pick: no strip S9 in this table, so it stays where it was');
  assert.equal(said(picked, ['pit', 'strip']), 'Follow the pick: this table shares no level with the one picked in, so it stays where it was');
});
