import assert from 'node:assert/strict';
import test from 'node:test';
import { doesLead, hereLead, neverRead, pathLead, placeAt, processesLead, rowsFor } from '../src/panels/unitSums.ts';
import { wordsOf } from '../src/panels/truckSums.ts';

const line = (over) => ({ row: 1, who: 'EX2', units: ['EX2'], line: 1, tasks: 0, held_above: false, ...over });
const processes = [
  { process: 'Waste dig', unit: 'bcm', open: false },
  { process: 'Coal dig', unit: 't', open: true },
];
const paths = (over) => ({ lines: [], units: [], processes, ...over });

test("a unit's path opens with its tasks, each unit's quantity on its own, and its hours against its first year", () => {
  // 1,000 + 340 tasks; 69.5 M of volume and 2 Mt never added; 25,000 + 2,817 h.
  const p = paths({
    lines: [line({ tasks: 1340 }), line({ row: 2, line: 2, held_above: true })],
    units: [
      { unit: 'EX2', process: 'Waste dig', tasks: 1000, quantity: 69_500_000, hours: 25_000 },
      { unit: 'EX2', process: 'Coal dig', tasks: 340, quantity: 2_000_000, hours: 2817 },
      { unit: 'EX1', process: 'Waste dig', tasks: 7, quantity: 5, hours: 5 },
    ],
  });
  assert.equal(wordsOf(pathLead('EX2', p, 7300, ['Waste dig'])), "EX2's path has 1,340 tasks, 69.5 MBCM and 2.00 Mt: 27,817 h of work, against 7,300 h in its first year. Line 2 takes nothing: the lines above it have every task.");
});

test('a line of two rows takes something if either does, and a class line that takes nothing is not its own', () => {
  const p = paths({ lines: [line({ tasks: 0 }), line({ row: 2, tasks: 5 }), line({ row: 3, who: 'PC5500', line: 9 })], units: [{ unit: 'EX2', process: 'Waste dig', tasks: 5, quantity: 950, hours: 3 }] });
  assert.equal(wordsOf(pathLead('ex2', p, undefined, [])), "ex2's path has 5 tasks and 950 BCM: 3 h of work.");
});

test('with no path, a unit digs what no path names, or nothing', () => {
  assert.equal(wordsOf(pathLead('LD1', paths({}), 7300, ['Coal dig'])), 'LD1 has no path, so it digs Coal dig anywhere its rates allow: no path names it. It works 7,300 h in its first year.');
  assert.equal(wordsOf(pathLead('LD1', paths({}), undefined, ['Waste dig'])), "LD1 has no path, and other units' paths have Waste dig, so it digs nothing.");
  assert.equal(wordsOf(pathLead('LD1', paths({}), undefined, [])), 'LD1 has no path, and does no process yet.');
});

const rows = [
  { unit: 'EX1', process: 'Waste dig', where: 'strip: 3', rate: '2100' },
  { unit: 'EX1', process: 'Waste dig', where: '', rate: '1900' },
  { unit: 'PC5500', process: 'Waste dig', where: '', rate: '1500' },
  { unit: 'PC5500', process: 'Coal dig', where: '', rate: 'Area settings › rate' },
];
const ex1 = { name: 'EX1', cls: 'PC5500' };

test("a unit's own rates and its class's, and the rows never read after one that fits every block", () => {
  const its = rowsFor(rows, ex1, 'waste dig');
  assert.deepEqual(its, { own: [0, 1], cls: [2] });
  assert.deepEqual(neverRead(rows, its), { rows: [2], by: 1 });
  assert.equal(neverRead(rows, rowsFor(rows, ex1, 'Coal dig')), null);
  // A class's row above its own is the one read: the table's order is what counts.
  const turned = [rows[2], rows[0], rows[1]];
  assert.deepEqual(neverRead(turned, rowsFor(turned, ex1, 'Waste dig')), { rows: [1, 2], by: 0 });
});

test('a rate that changes on dates: its rows are one place, and only a second from one day is never read', () => {
  const r = (where, from, rate, unit = 'EX1') => ({ unit, process: 'Waste dig', where, from, rate });
  const on = (...own) => [own, rowsFor(own, ex1, 'Waste dig')];
  const cls = ex1.cls;
  assert.equal(neverRead(...on(r('', '', '1900'), r('', '2027-03-01', '1500'))), null);
  // Just added, its date still to type: the first is the one read.
  assert.deepEqual(neverRead(...on(r('', '', '1900'), r('', '', '1900'))), { rows: [1], by: 0 });
  assert.deepEqual(neverRead(...on(r('strip: 2', '2027-03-01', '1900'), r('strip: 2', '2027-03-01', '1700'), r('', '', '1500'))), { rows: [1], by: 0 });
  // All dated, so its class's holds before the first; from the start, and the class's is never read.
  assert.equal(neverRead(...on(r('', '2027-03-01', '1500'), r('', '', '1900', cls))), null);
  assert.deepEqual(neverRead(...on(r('', '2027-03-01', '1500'), r('', '', '1400'), r('', '', '1900', cls))), { rows: [2], by: 1 });
  const procs = [{ name: 'Waste dig', unit: 'bcm' }];
  assert.equal(wordsOf(doesLead(ex1, [r('', '', '1900'), r('', '2027-03-01', '1500')], procs)), 'EX1 does Waste dig at 1,900 BCM an operating hour, 1,500 from 1 Mar 2027.');
  assert.equal(wordsOf(doesLead(ex1, [r('', '', '=row.waste / 24')], procs)), 'EX1 does Waste dig at a rate by formula an operating hour.');
});

test('a new place goes ahead of the row read everywhere, or last where there is none', () => {
  assert.equal(placeAt(rows, rowsFor(rows, ex1, 'Waste dig')), 1);
  assert.equal(placeAt(rows, rowsFor(rows, ex1, 'Coal dig')), 3);
  assert.equal(placeAt(rows, rowsFor(rows, { name: 'LD1', cls: '' }, 'Coal dig')), 4);
});

test('what a unit does is said with its rate, in the field it takes down', () => {
  const procs = [
    { name: 'Waste dig', unit: 'bcm' },
    { name: 'Coal dig', unit: 't' },
  ];
  assert.equal(wordsOf(doesLead(ex1, rows, procs)), 'EX1 does Waste dig at 1,900 BCM an operating hour, 2,100 where strip: 3, and Coal dig at Area settings › rate.');
  assert.equal(wordsOf(doesLead({ name: 'LD1', cls: '' }, rows, procs)), 'LD1 does nothing yet: tick what it does and give it a rate.');
  assert.equal(wordsOf(doesLead({ name: 'EX1', cls: '' }, rows.slice(0, 1), procs)), 'EX1 does Waste dig at 2,100 BCM an operating hour where strip: 3, nowhere else.');
});

test("when a unit's here", () => {
  assert.equal(wordsOf(hereLead({ name: 'EX1', count: '2', calendar: 'Site' }, 14_600, '', '', ['LD1'])), "EX1, counted 2 times, works 14,600 h in its first year on the calendar Site, as LD1 does. It's here from start to end.");
  assert.equal(wordsOf(hereLead({ name: 'EX1', count: '', calendar: 'Site' }, undefined, '2027-07-01', '', [])), "EX1 works to Site. It's here from 2027-07-01.");
});

test('the processes in their order on a block, with what is missing', () => {
  const p = (name, order, over = {}) => ({ name, order, field: 'volume', digs: '', on: '', ...over });
  assert.equal(wordsOf(processesLead([p('Waste dig', '1'), p('Coal dig', '2')], [])), 'Two processes on a block, in order: Waste dig, then Coal dig.');
  assert.equal(wordsOf(processesLead([p('Waste dig', '1', { digs: 'no' }), p('Coal dig', '1', { digs: 'no' })], ['Coal dig'])), "Two processes: Waste dig and Coal dig, which don't wait on each other. No unit does Coal dig: give one a rate for it on Equipment. Neither is marked as digging, so a dependency that goes by what digs links nothing.");
  assert.equal(wordsOf(processesLead([p('Drill', '1', { field: '' }), p('Blast', '2', { on: 'no' })], [])), 'One process: Drill. Drill is linked to no field, so there is nothing to take down.');
  assert.equal(wordsOf(processesLead([], [])), 'No process yet: add one, and link it to the field of the table it takes down.');
});
