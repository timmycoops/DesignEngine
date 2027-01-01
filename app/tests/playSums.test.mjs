import assert from 'node:assert/strict';
import test from 'node:test';
import { amountSaid, hiddenOf, hideKey, keepHidden, playLead } from '../src/panels/playSums.ts';
import { wordsOf } from '../src/panels/truckSums.ts';

const view = { processes: [{ name: 'Waste dig', unit: 'm3' }, { name: 'Coal dig', unit: 't' }], units: ['EX1', 'LD1'] };
// February: 1.34 M of waste, 257 kt of coal; EX1 works its 600 h, LD1 456 of 600, 76 %.
const periods = { what: 'by month', labels: ['2027-01', '2027-02'], done: [[0, 1_340_000], [0, 257_000]], worked: [[0, 600], [0, 456]], operating: [[600, 600], [600, 600]] };
const said = (pick, hidden = [], v = view, p = periods) => wordsOf(playLead(v, p, pick, new Set(hidden)));

test('play opens with the period by the processes own names, and how busy each unit is', () => {
  const words = said(1);
  assert.match(words, /^In Feb 2027: Waste dig 1\.34 MBCM, Coal dig 257 kt\. EX1 is busy all month; LD1 is busy 76 % of it\.$/);
  assert.match(said(0), /^In Jan 2027: Waste dig and Coal dig do nothing\. EX1 is idle; LD1 is idle\.$/);
});

test('a model with no waste says its own process names', () => {
  const ore = { processes: [{ name: 'Ore mining', unit: 't' }, { name: 'Drill', unit: 'm' }], units: ['EX1'] };
  assert.match(said(0, [], ore, { ...periods, labels: ['2027-02'], done: [[90_000], [1200]], worked: [[300]], operating: [[600]] }), /^In Feb 2027: Ore mining 90\.0 kt, Drill 1,200 m\. EX1 is busy 50 % of it\.$/);
});

test('what Show unticks is left out, kept for its schedule alone', () => {
  assert.match(said(1, [hideKey('process', 'Waste dig')]), /^In Feb 2027: Coal dig 257 kt\./);
  assert.match(said(1, [hideKey('process', 'Waste dig'), hideKey('process', 'coal dig')]), /no process is ticked under Show\./);
  const held = new Map();
  const storage = { getItem: (k) => held.get(k) ?? null, setItem: (k, v) => held.set(k, v) };
  keepHidden('a', new Set([hideKey('field', 'Ash')]), storage);
  assert.deepEqual([...hiddenOf('a', storage)], ['field:ash']);
  assert.equal(hiddenOf('b', storage).size, 0);
  keepHidden('a', new Set(), storage);
  assert.equal(hiddenOf('a', storage).size, 0);
});

test('many units: how many are busy throughout, and the least', () => {
  const many = { ...view, units: ['A', 'B', 'C', 'D', 'E'] };
  const p = { ...periods, worked: [[0, 600], [0, 600], [0, 600], [0, 300], [0, 600]], operating: Array(5).fill([600, 600]) };
  assert.match(said(1, [], many, p), /4 of 5 units are busy all month; D is the least, at 50 %\.$/);
  assert.equal(amountSaid(1200, 'm'), '1,200 m');
});
