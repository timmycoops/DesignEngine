// A table's measures as the pages show them (decision 0156): figures, a new one's name, and when they take the ratio's place.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { measureFigure, measuresShown, newMeasure } from '../src/panels/measureSums.ts';

test('a figure has two decimals under a hundred, none above, and a dash for none', () => {
  assert.deepEqual([7.645, -2.5, 99.994, 18_296.4, 0, null, undefined].map(measureFigure), ['7.65', '-2.50', '99.99', '18,296', '0.00', '—', '—']);
});

test('a new measure takes the first name free, in any case', () => {
  assert.equal(newMeasure(['strip', 'tonnes']), 'measure_1');
  assert.equal(newMeasure(['Measure_1', 'measure_3']), 'measure_2');
});

test('the run says whether there are any till they arrive, so a strip ratio is never shown and taken away', () => {
  const measures = [{ name: 'waste_coal', unit: 'BCM/t', each: [2.5], whole: 2.5 }];
  const asked = 'LOM||by month';
  assert.deepEqual(measuresShown(null, asked, true), { own: true, measures: [], said: [] });
  assert.deepEqual(measuresShown(null, asked, false), { own: false, measures: [], said: [] });
  assert.deepEqual(measuresShown({ of: asked, measures, said: [] }, asked, false), { own: true, measures, said: [] });
  // The last one taken out since the run was read: the ratio is back.
  assert.equal(measuresShown({ of: asked, measures: [], said: [] }, asked, true).own, false);
  // Those of another list of periods aren't this one's.
  assert.deepEqual(measuresShown({ of: 'LOM||by year', measures, said: [] }, asked, true), { own: true, measures: [], said: [] });
  assert.equal(measuresShown({ of: asked, measures: [], said: ["can't"] }, asked, true).own, true);
});
