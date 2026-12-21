import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cellsNaming, freeName, paramsOnGrouping, rangedParameterCsv, ratesGrid, ratesOrder, ratesToFix, rulesOfKind, rulesOfProcess, USUAL_PERIODS } from '../src/panels/schedulePages.ts';

const fleet = [
  { name: 'EX1', cls: 'PC' },
  { name: 'EX2', cls: 'PC' },
  { name: 'LD1', cls: '' },
];
const rows = [
  { unit: 'LD1', process: 'Coal dig', where: '', rate: '500' },
  { unit: 'ex1', process: 'Waste dig', where: 'strip: S1', rate: '1200' },
  { unit: 'PC', process: 'Waste dig', where: '', rate: '1000' },
  { unit: 'LD3', process: 'Coal dig', where: '', rate: '' },
  { unit: 'EX1', process: 'Waste dig', where: '', rate: '1100' },
];
const processes = ['Waste dig', 'Coal dig'];

test('the rates grid: units, then classes, then anyone the fleet hasn\'t; processes in their order; each cell its rows', () => {
  const g = ratesGrid(rows, fleet, processes);
  assert.deepEqual(g.who, [
    { name: 'EX1', kind: 'unit' },
    { name: 'EX2', kind: 'unit' },
    { name: 'LD1', kind: 'unit' },
    { name: 'PC', kind: 'class' },
    { name: 'LD3', kind: 'unknown' },
  ]);
  assert.deepEqual(g.columns, ['Waste dig', 'Coal dig']);
  assert.deepEqual(g.cell('EX1', 'Waste dig'), [1, 4], 'case aside, in the table\'s order');
  assert.deepEqual(g.cell('EX2', 'Waste dig'), [], 'its class has the rate, not it');
  assert.deepEqual(g.cell('PC', 'Waste dig'), [2]);
});

test('a process only the rates name is a column after the processes', () => {
  assert.deepEqual(ratesGrid([...rows, { unit: 'DZ1', process: 'Doze', where: '', rate: '900' }], fleet, processes).columns, ['Waste dig', 'Coal dig', 'Doze']);
});

test('the rates rows to fix: a unit not in the fleet, no rate, a process not in the list, nothing named', () => {
  const fix = ratesToFix([...rows, { unit: '', process: 'Haul', where: '', rate: '5' }], fleet, processes);
  assert.deepEqual(
    fix.map((f) => f.words),
    ['Row 4 names LD3, not a unit or class of the equipment', 'Row 4 has no rate', 'Row 6 names no unit or class', 'Row 6 names Haul, not one of the processes'],
  );
  assert.deepEqual(fix.map((f) => f.row), [3, 3, 5, 5]);
});

test('the rates in order: by unit the fleet\'s order, by process the processes\', ties as the table has them', () => {
  assert.deepEqual(ratesOrder(rows, 'unit', fleet, processes), [1, 4, 0, 2, 3]);
  assert.deepEqual(ratesOrder(rows, 'process', fleet, processes), [1, 2, 4, 0, 3]);
});

test('the rules of a kind, and the rules a process is in', () => {
  assert.deepEqual(rulesOfKind(['process order', 'Down the stack', 'hold', 'down the stack'], 'down the stack'), [1, 3]);
  assert.deepEqual(rulesOfKind(['process order', 'hold'], 'all'), [0, 1]);
  const deps = [
    { rule: 'process order', processes: '', on: '' },
    { rule: 'along the strip', processes: 'Waste dig', on: '' },
    { rule: 'link', processes: 'coal dig; Drill', on: '' },
    { rule: '', processes: '', on: '' },
  ];
  assert.deepEqual(rulesOfProcess(deps, 'Coal dig'), [0, 2]);
  assert.deepEqual(rulesOfProcess(deps, 'Waste dig'), [0, 1]);
});

test('a ranged parameter for a grouping: filtered on it, a row a group once, a name not taken', () => {
  assert.equal(rangedParameterCsv('Area', ['North', 'South', 'north', '']), 'when Area,value\nNorth,\nSouth,\n');
  assert.equal(rangedParameterCsv('Mining group', ['B1-B5', 'B6, B7'], 'lag_days'), 'when Mining group,lag_days\nB1-B5,\n"B6, B7",\n');
  assert.equal(freeName('Area settings', ['Haul', 'area settings', 'Area settings 2']), 'Area settings 3');
  assert.equal(freeName('Blast group settings', ['Area settings']), 'Blast group settings');
});

test('the setup cells naming a parameter table, and the tables filtered on a grouping', () => {
  const tables = [
    { part: 'dependencies', columns: ['rule', 'lag'], rows: [['along the strip', 'Area settings › lag_days'], ['down the stack', '2 d']] },
    { part: 'groups', columns: ['grouping', 'how', 'value'], rows: [['Mining group', 'every', 'area settings > n']] },
    { part: 'rates', columns: ['unit', 'rate'], rows: [['EX1', 'Haul › rate']] },
  ];
  assert.deepEqual(cellsNaming(tables, 'Area settings'), [
    { part: 'dependencies', row: 1, column: 'lag', reads: 'lag_days' },
    { part: 'groups', row: 1, column: 'value', reads: 'n' },
  ]);
  const params = [
    { name: 'Area settings', filters: ['Area'] },
    { name: 'Haul', filters: ['strip'] },
    { name: 'Both', filters: ['area', 'seam'] },
  ];
  assert.deepEqual(paramsOnGrouping(params, 'AREA').map((p) => p.name), ['Area settings', 'Both']);
  assert.deepEqual(paramsOnGrouping(params, ' '), []);
});

test('the usual horizon is the engine default: shifts, days, months, years', () => {
  assert.deepEqual(USUAL_PERIODS.map((p) => [p.period, p.length, p.to]), [['shift', '12', '6 months'], ['day', '', '2 years'], ['month', '', '5 years'], ['year', '', '']]);
});
