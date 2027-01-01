// The Analyse tab (decision 0117, workstream 3b): what a chart form asks for and waits for, the chart it makes and
// saves, what a click on a mark picks, and the drawing ECharts is given. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { chartOf, draftOf, drawing, fieldBoxes, fieldLabel, gridViewParams, markAt, markWords, newDraft, numbersText, reportWhen, rowsWords, saveChartParams, SERIES_LIGHT, stacks, toldApart } from '../src/panels/analyse.ts';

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
  assert.equal(d.by, '', 'no levels given: along alone');
  assert.equal(d.name, '');
  const levelled = newDraft(lists, ['pit', 'strip', 'block', 'seam'], ['Pit'], 'seam');
  assert.deepEqual([levelled.along, levelled.by], ['strip', 'seam'], 'along the strips, stacked by seam');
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

test('a chart along the months a run dug the rows in has no field along, no step, and is kept so', () => {
  const period = { scenario: 's1', every: 'month' };
  const d = { ...newDraft(lists), kind: 'line', along: '', period, step: '5', name: 'Ratio by month' };
  const made = chartOf(d).chart;
  assert.deepEqual([made.along, made.period, made.step], [undefined, period, undefined]);
  assert.deepEqual(saveChartParams('t1', d).period, period);
  assert.deepEqual([draftOf({ ...made, id: 'c1' }).period, draftOf({ ...made, id: 'c1' }).along], [period, '']);
  assert.equal(draftOf(chartOf(newDraft(lists)).chart).period, null);
  // A histogram goes along nothing, so it keeps none of it.
  assert.equal(chartOf({ ...d, kind: 'histogram' }).chart.period, undefined);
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
  const d = drawing(scatter, { words: '#000', muted: '#666', line: '#ddd', ground: '#fff', series: SERIES_LIGHT });
  assert.deepEqual(d.rowsOf, [[0, 3], [2]]);
  assert.deepEqual(d.option.series.map((s) => s.data), [[[100, 10], [300, 20]], [[80, 16]]]);
  assert.deepEqual(markAt(scatter, d.rowsOf, 0, 1), { series: 0, mark: 3 });
  assert.deepEqual(markAt(scatter, d.rowsOf, 1, 0), { series: 0, mark: 2 });
  assert.equal(markAt(scatter, d.rowsOf, 1, 5), null);
  assert.equal(markWords(scatter, 0, 3), 'row 4');
});

test('bars that add up stack; a quality’s sit side by side; colours in fixed order', () => {
  const look = { words: '#000', muted: '#666', line: '#ddd', ground: '#fff', series: SERIES_LIGHT };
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

test('a chart told apart by a field asks its legend for the words it draws, a blank for none', () => {
  assert.deepEqual(toldApart({ ...bars, by: 'seam' }), ['U', 'L']);
  assert.deepEqual(toldApart({ ...bars, by: 'seam', series: [{ ...bars.series[0], name: '(none)' }, bars.series[1]] }), ['', 'L']);
  assert.deepEqual(toldApart({ ...bars, kind: 'scatter', colours: ['L', ''], by: 'seam' }), ['L', '']);
  assert.deepEqual(toldApart(bars), [], 'a line a field has the colours in turn');
});

test('the line over a mark’s rows says how many, how many shown, and their solids', () => {
  assert.equal(rowsWords({ count: 2, rows: [{}, {}], solids: ['a', 'b'] }, 'strip 2'), '2 rows under strip 2; 2 solids on them');
  assert.equal(rowsWords({ count: 1234, rows: new Array(200).fill({}), solids: ['a'] }, 'U on strip 2'), '1,234 rows under U on strip 2, the first 200 shown; 1 solid on them');
});

// Workstream 3c-b: Copy numbers gives the table under the chart in its report, tab separated for Excel.
const cells = (text) => text.split('\r\n').map((l) => l.split('\t'));

test('Copy numbers: a stack’s places, its total column and total row, and the rows under each, values full', () => {
  assert.equal(stacks(bars), true);
  assert.deepEqual(cells(numbersText(bars)), [
    ['strip', 'U (t)', 'L (t)', 'Total (t)', 'Rows'],
    ['1', '100', '', '100', '1'],
    ['2', '120', '80', '200', '2'],
    ['3', '300', '', '300', '1'],
    ['Total', '520', '80', '600', '4'],
  ]);
  // Full values, not the screen's words: Excel adds them exactly.
  const fine = { ...bars, series: [{ ...bars.series[0], marks: [mark(1234.5678, 1), mark(0.00012, 1), mark(2, 1)] }] };
  assert.deepEqual(cells(numbersText(fine))[1], ['1', '1234.5678', '1']);
  assert.deepEqual(cells(numbersText(fine))[2], ['2', '0.00012', '1']);
});

test('Copy numbers: a quality sits side by side with no total column, and its total row cell is empty', () => {
  const ash = { ...bars, series: [...bars.series.map((s) => ({ ...s, unit: '%', adds_up: false })), { name: 'tonnes', unit: 't', adds_up: true, marks: [mark(100, 1), mark(200, 2), mark(300, 1)] }] };
  assert.equal(stacks(ash), false);
  const rows = cells(numbersText(ash));
  assert.deepEqual(rows[0], ['strip', 'U (%)', 'L (%)', 'tonnes (t)', 'Rows']);
  assert.deepEqual(rows.at(-1), ['Total', '', '', '600', '8'], 'bars side by side: a place’s rows are each series’ added');
  const quality = { ...bars, series: bars.series.map((s) => ({ ...s, unit: '%', adds_up: false })) };
  assert.equal(cells(numbersText(quality)).length, 4, 'no total row when nothing adds up');
});

test('Copy numbers: a line’s rows are its first field’s; a scatter gives its points, a row each, with their colour', () => {
  const line = { ...bars, kind: 'line' };
  assert.equal(stacks(line), false);
  assert.deepEqual(cells(numbersText(line))[2], ['2', '120', '80', '1']);
  const scatter = {
    name: 's', kind: 'scatter', rows: 3, across: '', categories: [], said: [], of: 3, colours: ['U', 'L'],
    series: [{ name: 'ash', unit: '%', adds_up: false, marks: [] }, { name: 'cv', unit: 'MJ/kg', adds_up: false, marks: [] }],
    points: [{ x: 12.5, y: 25.1, by: 0, row: 0 }, { x: 14, y: 24, by: 1, row: 2 }],
  };
  assert.deepEqual(cells(numbersText(scatter, 'seam')), [
    ['Row', 'ash (%)', 'cv (MJ/kg)', 'seam'],
    ['1', '12.5', '25.1', 'U'],
    ['3', '14', '24', 'L'],
  ]);
  assert.deepEqual(cells(numbersText({ ...scatter, colours: [] }))[0], ['Row', 'ash (%)', 'cv (MJ/kg)'], 'no colour column when the points aren’t coloured');
});

test('a table’s reports are listed by when they were written', () => {
  assert.equal(reportWhen('Reserves Base table report 2026-12-04 1310'), '4 Dec 2026 13:10');
  assert.equal(reportWhen('Reserves Base table report 2026-12-04 1310 2'), '4 Dec 2026 13:10 2');
  assert.equal(reportWhen('A table report table report 2026-12-04 0905'), '4 Dec 2026 09:05', 'a table named with the words in it');
});
