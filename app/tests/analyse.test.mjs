// The Analyse tab (decision 0117, workstream 3b): what a chart form asks for and waits for, the chart it makes and
// saves, what a click on a mark picks, and the drawing ECharts is given. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { chartOf, draftOf, drawing, fieldBoxes, fieldLabel, gridViewParams, markAt, markWords, newDraft, rowsWords, saveChartParams, SERIES_LIGHT } from '../src/panels/analyse.ts';

const lists = {
  words: ['strip', 'seam'],
  fields: [
    { name: 'ash', unit: '%', rule: 'weighted by tonnes', adds_up: false, calculated: false },
    { name: 'tonnes', unit: 't', rule: 'adds up', adds_up: true, calculated: false },
  ],
};

test('a new chart is bars of the first field that adds up, along the first level', () => {
  const d = newDraft(lists);
  assert.equal(d.kind, 'bars');
  assert.deepEqual(d.fields, ['tonnes']);
  assert.equal(d.along, 'strip');
  assert.equal(d.name, '');
});

test('the form says what it waits for, in a planner’s words', () => {
  const d = newDraft(lists);
  assert.deepEqual(chartOf({ ...d, fields: [] }), { wait: 'Pick a field to chart' });
  assert.deepEqual(chartOf({ ...d, along: '' }), { wait: 'Pick what the bars go along' });
  assert.deepEqual(chartOf({ ...d, kind: 'line', along: '' }), { wait: 'Pick what the line goes along' });
  assert.deepEqual(chartOf({ ...d, kind: 'scatter', fields: ['tonnes'] }), { wait: 'Pick a field across and a field up' });
  assert.deepEqual(chartOf({ ...d, kind: 'histogram', step: '0' }), { wait: 'A bin or step width is a number above 0' });
  assert.deepEqual(chartOf({ ...d, kind: 'histogram', step: 'ten' }), { wait: 'A bin or step width is a number above 0' });
});

test('each kind keeps only what it takes', () => {
  const d = { ...newDraft(lists), by: 'seam', step: '5', countRows: true };
  const bars = chartOf(d).chart;
  // A chart not yet saved is drawn under an id the engine reads (32 hex digits), never an empty one.
  assert.match(bars.id, /^[0-9a-f]{32}$/);
  assert.deepEqual([bars.along, bars.by, bars.step, bars.count_rows], ['strip', 'seam', undefined, undefined]);
  const hist = chartOf({ ...d, kind: 'histogram', fields: ['ash'] }).chart;
  assert.deepEqual([hist.along, hist.by, hist.step, hist.count_rows], [undefined, 'seam', 5, true]);
  const line = chartOf({ ...d, kind: 'line', fields: ['tonnes', 'ash'] }).chart;
  assert.deepEqual([line.fields, line.by, line.step], [['tonnes', 'ash'], undefined, 5]);
  const scatter = chartOf({ ...d, kind: 'scatter', fields: ['tonnes', 'ash', 'more'] }).chart;
  assert.deepEqual([scatter.fields, scatter.along, scatter.by], [['tonnes', 'ash'], undefined, 'seam']);
});

test('field boxes: one for bars, across and up for a scatter, a spare one for a line', () => {
  assert.deepEqual(fieldBoxes('bars', ['tonnes', 'ash']), ['tonnes']);
  assert.deepEqual(fieldBoxes('scatter', ['tonnes']), ['tonnes', '']);
  assert.deepEqual(fieldBoxes('line', ['tonnes']), ['tonnes', '']);
  assert.deepEqual(fieldBoxes('histogram', []), ['']);
  assert.deepEqual([fieldLabel('scatter', 0), fieldLabel('scatter', 1), fieldLabel('line', 1), fieldLabel('bars', 0)], ['Across', 'Up', 'Field 2', 'Field']);
});

test('saved only with a name; a saved chart changed keeps its id', () => {
  const d = newDraft(lists);
  assert.equal(saveChartParams('t1', d), null);
  const p = saveChartParams('t1', { ...d, name: ' Tonnes by strip ', when: { range: 'East' } });
  assert.deepEqual(p, { table: 't1', name: 'Tonnes by strip', kind: 'bars', when: { range: 'East' }, fields: ['tonnes'], along: 'strip', count_rows: false });
  assert.equal(saveChartParams('t1', { ...d, name: 'x' }, 'c9').chart, 'c9');
  const back = draftOf({ id: 'c9', name: 'Tonnes by strip', kind: 'histogram', fields: ['ash'], step: 2.5, count_rows: true });
  assert.deepEqual([back.step, back.countRows, back.along, back.when], ['2.5', true, '', {}]);
});

test('a view keeps the grid’s filter, grouping, fields and sort', () => {
  const p = gridViewParams('t1', ' Upper ', { when: { seam: 'U' }, group: ['strip'], columns: ['tonnes'], sort: { column: 'tonnes', descending: true } }, 'v2');
  assert.deepEqual(p, { table: 't1', view: 'v2', name: 'Upper', when: { seam: 'U' }, group: ['strip'], columns: ['tonnes'], sort: { column: 'tonnes', descending: true } });
  assert.equal('sort' in gridViewParams('t1', 'x', { when: {}, group: [], columns: [], sort: null }), false);
});

const mark = (value, rows) => ({ value, rows, words: {} });
const bars = {
  name: 'c', kind: 'bars', rows: 4, across: 'strip', categories: ['1', '2', '3'], said: [],
  series: [
    { name: 'U', unit: 't', adds_up: true, marks: [mark(100, 1), mark(120, 1), mark(300, 1)] },
    { name: 'L', unit: 't', adds_up: true, marks: [mark(null, 0), mark(80, 1), mark(null, 0)] },
  ],
};

test('a click on a bar picks its series and place; an empty one picks nothing', () => {
  assert.deepEqual(markAt(bars, null, 1, 1), { series: 1, mark: 1 });
  assert.equal(markAt(bars, null, 1, 0), null);
  assert.equal(markAt(bars, null, 2, 0), null);
  assert.equal(markWords(bars, 1, 1), 'L on strip 2');
  assert.equal(markWords({ ...bars, series: [bars.series[0]] }, 0, 2), 'strip 3');
});

test('a click on a point picks its row, whichever colour it was drawn in', () => {
  const scatter = {
    name: 's', kind: 'scatter', rows: 4, across: 'tonnes', categories: [], said: [], series: [{ name: 'tonnes', unit: 't', adds_up: true, marks: [] }, { name: 'ash', unit: '%', adds_up: false, marks: [] }],
    points: [{ x: 100, y: 10, by: 0, row: 0 }, { x: 80, y: 16, by: 1, row: 2 }, { x: 300, y: 20, by: 0, row: 3 }],
    colours: ['U', 'L'],
  };
  const d = drawing(scatter, { text: '#000', muted: '#666', border: '#ddd', series: SERIES_LIGHT });
  assert.deepEqual(d.rowsOf, [[0, 3], [2]]);
  assert.deepEqual(d.option.series.map((s) => s.data), [[[100, 10], [300, 20]], [[80, 16]]]);
  assert.deepEqual(markAt(scatter, d.rowsOf, 0, 1), { series: 0, mark: 3 });
  assert.deepEqual(markAt(scatter, d.rowsOf, 1, 0), { series: 0, mark: 2 });
  assert.equal(markAt(scatter, d.rowsOf, 1, 5), null);
  assert.equal(markWords(scatter, 0, 3), 'row 4');
});

test('bars that add up stack; a quality’s sit side by side; colours in fixed order', () => {
  const look = { text: '#000', muted: '#666', border: '#ddd', series: SERIES_LIGHT };
  const stacked = drawing(bars, look).option;
  assert.deepEqual(stacked.series.map((s) => s.stack), ['all', 'all']);
  assert.deepEqual(stacked.xAxis.data, ['1', '2', '3']);
  assert.deepEqual(stacked.series[1].data, [null, 80, null]);
  assert.deepEqual(stacked.color.slice(0, 2), ['#257de0', '#f47230']);
  assert.deepEqual(stacked.legend.data, ['U', 'L']);
  const quality = drawing({ ...bars, series: bars.series.map((s) => ({ ...s, unit: '%', adds_up: false })) }, look).option;
  assert.deepEqual(quality.series.map((s) => s.stack), [undefined, undefined]);
  const one = drawing({ ...bars, series: [bars.series[0]] }, look).option;
  assert.equal(one.legend, undefined);
  assert.equal(one.yAxis.name, 'U (t)');
});

test('the line over a mark’s rows says how many, how many shown, and their solids', () => {
  assert.equal(rowsWords({ count: 2, rows: [{}, {}], solids: ['a', 'b'] }, 'strip 2'), '2 rows under strip 2; 2 solids on them');
  assert.equal(rowsWords({ count: 1234, rows: new Array(200).fill({}), solids: ['a'] }, 'U on strip 2'), '1,234 rows under U on strip 2, the first 200 shown; 1 solid on them');
});
