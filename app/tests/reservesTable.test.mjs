// The reserves table's fields as rows (decision 0075): rows by folder, words for fields, CSV and where a picked leaf
// shows, on a made-up breakdown. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { breakdownCsv, cellText, childWords, nodeAt, nodeCalled, nodeLead, nodeSummary, plural, wordsOnce, decimals, densityOfTonnes, fieldLabel, fieldRows, isDetail, asPutBack, isolation, mainFields, nodeForLeaf } from '../src/panels/reservesTable.ts';

const field = (column, unit, values, words = null) => {
  const parts = column.split('\\');
  return { column, folders: parts.slice(0, -1), name: parts[parts.length - 1], unit, values, words };
};
// Block B1: its total and seams U and L.
const b = {
  levels: ['pit', 'strip', 'block', 'seam', 'bench'],
  node: ['Pit', '3', 'B1'],
  columns: [
    { label: 'B1', path: ['Pit', '3', 'B1'], depth: 0, leaves: 3, opens: true, open: true },
    { label: 'U', path: ['Pit', '3', 'B1', 'U'], depth: 1, leaves: 2, opens: true, open: false },
    { label: 'L', path: ['Pit', '3', 'B1', 'L'], depth: 1, leaves: 1, opens: true, open: false },
  ],
  fields: [
    field('Imported\\Coal\\volume', 'm3', [3000, 1000, 2000]),
    field('Imported\\Coal\\rd', 't/m3', [1.45, 1.4, 1.475]),
    field('Imported\\Waste\\volume', 'm3', [9000.25, 9000.25, null]),
    field('ROM\\section', '', [null, null, null], ['U; L', 'U', 'L']),
    field('ROM\\Coal\\as_rom', '', [15.123, 16, 14.5]),
  ],
};

test('rows run by top folder then sub-folder, fields straight under a top folder first, details left out unless asked', () => {
  const rows = fieldRows(b, false, new Set());
  assert.deepEqual(rows.map((r) => `${r.kind}:${r.label}`), ['folder:ROM', 'folder:Coal', 'field:ROM ash'], 'Main fields: the ROM ash it has, what came in left to Every field');
  const every = fieldRows(b, true, new Set());
  assert.deepEqual(every.filter((r) => r.kind === 'folder' && r.depth === 0).map((r) => r.label), ['Imported', 'ROM'], 'every field in the order the table has it');
  assert.ok(every.some((r) => r.kind === 'field' && r.key === 'Imported\\Coal\\rd'), 'every field when asked');
  const folded = fieldRows(b, true, new Set(['Imported', 'ROM\\Coal']));
  assert.deepEqual(folded.map((r) => r.label), ['Imported', 'ROM', 'section', 'Coal']);
});

// Waste allocation plan, decision 5: schedule fields sit under Scheduled, a section a process, after its waste, each
// section read out with its folders; a words column there shows its words.
test('schedule fields show under Scheduled, a section a process', () => {
  const node = {
    ...b,
    fields: [
      field('Scheduled\\Waste\\volume', 'm3', [50000, 50000, null]),
      field('Scheduled\\Waste\\Dragline\\Prime Volume', 'm3', [40000, 40000, 0]),
      field('Scheduled\\Waste\\Dragline\\Total Volume', 'm3', [48000, 48000, 0]),
      field('Scheduled\\Waste\\Drill and Blast\\Volume', 'm3', [10000, 0, 10000]),
      field('Scheduled\\Waste\\Dragline\\Method', '', [null, null, null], ['Strip', 'Strip', '']),
    ],
  };
  const main = fieldRows(node, false, new Set());
  assert.deepEqual(main.map((r) => `${r.kind}:${r.label}:${r.kind === 'field' ? r.unit : ''}`), ['folder:Scheduled:', 'folder:Waste:', 'field:Waste:BCM'], 'Main fields: the scheduled waste, in BCM');
  const rows = fieldRows(node, true, new Set());
  assert.deepEqual(rows.map((r) => `${r.kind}:${r.label}`), ['folder:Scheduled', 'folder:Waste', 'field:volume', 'folder:Waste › Dragline', 'field:Prime Volume', 'field:Total Volume', 'field:Method', 'folder:Waste › Drill and Blast', 'field:Volume']);
  const prime = rows.find((r) => r.kind === 'field' && r.key === 'Scheduled\\Waste\\Dragline\\Prime Volume');
  assert.equal(prime.kind === 'field' && cellText(prime.field, 0), '40,000.0');
  const method = rows.find((r) => r.kind === 'field' && r.label === 'Method');
  assert.equal(method.kind === 'field' && cellText(method.field, 1), 'Strip');
});

// App review brief, 17 Nov, item 2: under each folder, Main fields shows the density its tonnes are on, so volume × it is
// the tonnes shown (B1's coal, from the brief: lab RD 1.444 under Imported, in situ 1.415 under Insitu, and the ROM
// density under ROM), never the air-dried tonnes a cubic metre, which an older table called rd_adt.
test("a folder's tonnes are on its own density; Main fields reads the tonnes, Every field every density", () => {
  const v = 1267.8;
  const node = {
    ...b,
    fields: [
      field('Imported\\Coal\\volume', 'm3', [v]),
      field('Imported\\Coal\\rd', 't/m3', [1.444]),
      field('Imported\\Coal\\rd_adt', 't/m3', [1.444]),
      field('Imported\\Coal\\tonnes', 't', [v * 1.444]),
      field('Insitu\\Coal\\volume', 'm3', [v]),
      field('Insitu\\Coal\\rd', 't/m3', [1.444]),
      field('Insitu\\Coal\\rd_is', 't/m3', [1.415]),
      field('Insitu\\Coal\\rd_adt', 't/m3', [1.349]),
      field('Insitu\\Coal\\tonnes', 't', [v * 1.415]),
      field('Insitu\\Coal\\tonnes_ad', 't', [v * 1.349]),
      field('ROM\\Coal\\volume', 'm3', [v]),
      field('ROM\\Coal\\rd_is', 't/m3', [1.415]),
      field('ROM\\Coal\\rd_rom', 't/m3', [1.39]),
      field('ROM\\Coal\\tonnes', 't', [v * 1.39]),
      field('Insitu\\Waste\\volume', 'm3', [500]),
    ],
  };
  const rows = fieldRows(node, false, new Set()).filter((r) => r.kind === 'field');
  assert.deepEqual(rows.map((r) => `${r.key}=${r.label}`), ['Insitu\\Coal\\tonnes=In situ coal', 'Insitu\\Waste\\volume=Waste', 'ROM\\Coal\\tonnes=ROM coal'], 'Main fields: the tonnes, ROM coal from ROM with nothing scheduled, the waste from in situ');
  const names = (folder) => node.fields.filter((f) => f.folders.join('\\') === folder).map((f) => f.name);
  assert.equal(densityOfTonnes(['Insitu', 'Coal'], names('Insitu\\Coal')), 'rd_is');
  assert.equal(densityOfTonnes(['ROM', 'Coal'], names('ROM\\Coal')), 'rd_rom');
  for (const [folder, rd] of [['Insitu\\Coal', 'rd_is'], ['ROM\\Coal', 'rd_rom']]) {
    const value = (name) => node.fields.find((f) => f.column === `${folder}\\${name}`)?.values[0];
    assert.ok(Math.abs(value('volume') * value(rd) - value('tonnes')) <= 1e-9 * value('tonnes'), folder);
  }
  assert.equal(densityOfTonnes(['Insitu', 'Waste'], ['volume']), null, 'no tonnes, no density shown');
  assert.equal(fieldLabel('rd_adt'), 'tonnes, air dried, per m³', 'an older table reads as it is named now');
  assert.equal(fieldLabel('tonnes_ad_per_m3'), 'tonnes, air dried, per m³');
  assert.ok(isDetail('rd_adt') && isDetail('tonnes_ad_per_m3'));
  assert.ok(fieldRows(node, true, new Set()).some((r) => r.key === 'Insitu\\Coal\\rd_adt'), 'Every field still shows it');
});

// Tim, 8 December, beside the prototype: Main fields is the prototype's eight, worded, in its order whatever order the
// table brought them in, grouped by the folder each came from; a table with none of them (a CSV of its own) shows every
// folder.
test("Main fields: the prototype's eight, worded and in order; a table without them shows every folder", () => {
  const node = {
    ...b,
    fields: [
      field('Imported\\Coal\\tonnes', 't', [1]),
      field('Scheduled\\Coal\\tonnes', 't', [1]),
      field('Summary\\Ratios\\rom_waste', 'm3', [9]),
      field('Summary\\Ratios\\strip_ratio', 'bcm/t', [9]),
      field('Summary\\Balance\\c_rom', 'm3', [1]),
      field('ROM\\Coal\\tonnes', 't', [1]),
      field('Loss\\Roof\\tonnes', 't', [1]),
      field('Insitu\\Coal\\tonnes', 't', [1]),
      field('Summary\\Ratios\\clean_coal_yield', 't/t', [0.9]),
      field('Scheduled\\Coal\\as_rom', '%', [12]),
      field('ROM\\Coal\\as_rom', '%', [13]),
      field('Scheduled\\Coal\\ts_rom', '%', [0.5]),
      field('Scheduled\\Waste\\volume', 'm3', [9]),
      field('ROM\\Waste\\volume', 'm3', [9]),
      field('ROM\\Clean coal\\tonnes', 't', [0.9]),
      field('ROM\\Clean coal\\as_rom', '%', [8]),
      field('Insitu\\Coal\\volume', 'm3', [1]),
    ],
  };
  const rows = fieldRows(node, false, new Set());
  assert.deepEqual(rows.map((r) => (r.kind === 'folder' ? `[${r.label}]` : r.label)), [
    '[Insitu]', '[Coal]', 'In situ coal',
    '[ROM]', '[Clean coal]', 'Clean coal',
    '[Scheduled]', '[Coal]', 'ROM coal', 'ROM ash', 'ROM sulphur', '[Waste]', 'Waste',
    '[Summary]', '[Ratios]', 'Strip ratio', 'Yield',
  ]);
  assert.deepEqual(mainFields(node.fields).map((m) => m.field.column), [
    'Insitu\\Coal\\tonnes', 'ROM\\Clean coal\\tonnes', 'Scheduled\\Coal\\tonnes', 'Scheduled\\Coal\\as_rom', 'Scheduled\\Coal\\ts_rom', 'Scheduled\\Waste\\volume', 'Summary\\Ratios\\strip_ratio', 'Summary\\Ratios\\clean_coal_yield',
  ], 'each from Scheduled first, never ROM where Scheduled has it');
  const hidden = fieldRows(node, false, new Set(), new Set(['Scheduled\\Coal\\as_rom']));
  assert.ok(!hidden.some((r) => r.label === 'ROM ash'), 'one hidden stays hidden');
  const own = { ...b, fields: [field('Survey\\volume', 'm3', [1]), field('Grade\\as', '', [1])] };
  assert.deepEqual(fieldRows(own, false, new Set()).filter((r) => r.kind === 'folder').map((r) => r.label), ['Survey', 'Grade']);
});

test('fields are worded and shown to their unit', () => {
  assert.equal(fieldLabel('as_is'), 'as, in situ');
  assert.equal(fieldLabel('tonnes_ad'), 'tonnes, air dried');
  assert.equal(fieldLabel('volume'), 'volume');
  assert.ok(isDetail('rd_rom') && !isDetail('thickness'));
  assert.equal(decimals('t/m3'), 3);
  assert.equal(cellText(b.fields[2], 0), '9,000.3');
  assert.equal(cellText(b.fields[2], 2), '');
  assert.equal(cellText(b.fields[3], 0), 'U; L');
  assert.equal(cellText(b.fields[4], 0), '15.12');
});

test('CSV keeps exact values, a column a node', () => {
  const csv = breakdownCsv(b).split('\n');
  assert.equal(csv[0], 'field,unit,Pit > 3 > B1,Pit > 3 > B1 > U,Pit > 3 > B1 > L');
  assert.equal(csv[3], 'Imported\\Waste\\volume,m3,9000.25,9000.25,');
  assert.equal(csv[4], 'ROM\\section,,U; L,U,L');
});

test('a picked leaf shows on its block, its seam opened', () => {
  assert.deepEqual(nodeForLeaf(b.levels, ['Pit', '3', 'B1', 'U', '110'], 'seam'), { node: ['Pit', '3', 'B1'], open: [['Pit', '3', 'B1', 'U']] });
  assert.deepEqual(nodeForLeaf(['strip', 'block'], ['3', 'B1'], null), { node: ['3'], open: [['3', 'B1']] });
  // One seam test everywhere (decision 0129, workstream 3): a level named Seam or horizon is the seam.
  assert.deepEqual(nodeForLeaf(['Strip', 'Block', 'Seam', 'Bench'], ['3', 'B1', 'U', '110'], 'Seam'), { node: ['3', 'B1'], open: [['3', 'B1', 'U']] });
  assert.deepEqual(nodeForLeaf(['strip', 'block', 'ply'], ['3', 'B1', 'U'], 'ply'), { node: ['3', 'B1'], open: [['3', 'B1', 'U']] });
});

test("a block's dip reads in degrees, its geometry with the detail fields (decision 0086)", async () => {
  const { unitName } = await import('../src/panels/format.ts');
  assert.equal(unitName('deg'), '°');
  assert.ok(['width', 'dip', 'centroid_z'].every(isDetail) && !isDetail('thickness'));
});

test("Isolate its solids: their layers alone, the rest on them hidden, and only what it changed put back", () => {
  const objects = [
    { id: 'a1', layer: 'blocks', kind: 'solid', hidden: false },
    { id: 'a2', layer: 'blocks', kind: 'solid', hidden: true },
    { id: 'b1', layer: 'blocks', kind: 'solid', hidden: false },
    { id: 'b2', layer: 'blocks', kind: 'solid', hidden: true },
    { id: 'c1', layer: 'blocks2', kind: 'solid', hidden: false },
    { id: 't', layer: 'blocks', kind: 'table', hidden: false },
    { id: 'g', layer: 'grids', kind: 'grid', hidden: false },
  ];
  const layers = [
    { id: 'blocks', visible: true },
    { id: 'blocks2', visible: false },
    { id: 'grids', visible: true },
    { id: 'toes', visible: false },
  ];
  const got = isolation(['a1', 'a2', 'c1'], objects, layers);
  assert.deepEqual(got.showLayers, ['blocks', 'blocks2']);
  // Only layers that were on go off; a layer already off is left alone.
  assert.deepEqual(got.hideLayers, ['grids']);
  // b2 was hidden already, so it isn't in what's hidden (nor shown again when put back); the table isn't drawn.
  assert.deepEqual(got.hide, ['b1']);
  assert.deepEqual(got.unhide, ['a2']);
});

test('Show then Isolate: Isolate starts from the screen as Show found it, so the layers Show put back go off again', () => {
  const objects = [
    { id: 'a1', layer: 'blocks', kind: 'solid', hidden: false },
    { id: 'b1', layer: 'blocks', kind: 'solid', hidden: false },
    { id: 't1', layer: 'toes', kind: 'string', hidden: false },
  ];
  const before = [
    { id: 'blocks', visible: true },
    { id: 'toes', visible: true },
    { id: 'grids', visible: false },
  ];
  // Show: blocks alone. The screen now has toes off; what Show keeps to put back is `before`.
  const duringShow = [
    { id: 'blocks', visible: true },
    { id: 'toes', visible: false },
    { id: 'grids', visible: false },
  ];
  const start = asPutBack(objects, duringShow, { layers: before, changed: null });
  assert.deepEqual(start.layers, before, 'the toes come back on with Show put back');
  const iso = isolation(['a1'], start.objects, start.layers);
  assert.deepEqual(iso.hideLayers, ['toes'], 'so Isolate turns them off again');
  assert.deepEqual(iso.hide, ['b1']);

  // Isolate, then Isolate another node: b1 was hidden by the first, and is shown again before the second works out its own.
  const afterIso = objects.map((o) => (o.id === 'b1' ? { ...o, hidden: true } : o));
  const again = asPutBack(afterIso, duringShow, { layers: before, changed: iso });
  assert.equal(again.objects.find((o) => o.id === 'b1').hidden, false);
  assert.deepEqual(isolation(['b1'], again.objects, again.layers).hide, ['a1'], 'the second hides a1, and b1 is its own');
  assert.equal(asPutBack(objects, before, null).layers, before, 'nothing alone: the screen as it is');
});

test("words the same under every node as the node itself are said once, in the node's column: the run's audit on every leaf", () => {
  const audit = { column: 'Summary\Audit\parameters', folders: ['Summary', 'Audit'], name: 'parameters', unit: '', values: [null, null, null, null], words: ['Reserves assumptions r2', 'Reserves assumptions r2', 'Reserves assumptions r2', 'Reserves assumptions r2'] };
  assert.equal(wordsOnce(audit), true);
  assert.equal(cellText(audit, 0), 'Reserves assumptions r2');
  assert.deepEqual([1, 2, 3].map((i) => cellText(audit, i)), ['', '', '']);
  const seams = { ...audit, words: ['U; M', 'U', 'M', null] };
  assert.equal(wordsOnce(seams), false, 'words that differ stay under each node');
  assert.deepEqual([0, 1, 2].map((i) => cellText(seams, i)), ['U; M', 'U', 'M']);
  assert.equal(wordsOnce({ ...audit, words: ['', 'x'] }), false, 'nothing at the node: not said once');
  assert.equal(wordsOnce({ ...audit, words: ['Strip', 'Strip', ''] }), false, 'a node with none keeps its blank');
  assert.equal(wordsOnce({ ...audit, words: ['only'] }), false, 'one column: nothing to save');
});

// A table of one pit opens on the pit, not on an "All" above it (Tim, 8 December 2026, beside the prototype).
test('a table opens on its one top node, else on the whole table', async () => {
  const { soleTop } = await import('../src/panels/reservesTable.ts');
  const leaf = (path) => ({ path, children: [] });
  const pit = { path: ['Pit'], children: [leaf(['Pit', '1']), leaf(['Pit', '2'])] };
  assert.equal(soleTop({ path: [], children: [pit] }), pit, 'one pit: the pit');
  assert.equal(soleTop({ path: [], children: [pit, { path: ['North'], children: [] }] }), null, 'two pits: the whole table');
  assert.equal(soleTop({ path: [], children: [] }), null, 'an empty table: the whole table');
  assert.equal(soleTop(pit), null, 'only from the top of the tree');
  assert.equal(soleTop(null), null, 'no tree yet');
});

// Tim, 8 December, beside the prototype: the line above the table reads the node's coal and waste, the scheduled first,
// then what's across; the tree's node found by its path for its children's buttons.
test('the line above the table: coal and waste, scheduled first, then what is across', () => {
  const node = {
    ...b,
    node: ['Pit', '3'],
    columns: [
      { label: '3', path: ['Pit', '3'], depth: 0, leaves: 120, opens: true, open: true },
      { label: 'B1', path: ['Pit', '3', 'B1'], depth: 1, leaves: 60, opens: true, open: false },
      { label: 'B2', path: ['Pit', '3', 'B2'], depth: 1, leaves: 60, opens: true, open: false },
    ],
    fields: [
      field('ROM\\Coal\\tonnes', 't', [5000, 2000, 3000]),
      field('Scheduled\\Coal\\tonnes', 't', [4800.4, 1900, 2900]),
      field('Scheduled\\Waste\\volume', 'm3', [64000, 30000, 34000]),
    ],
  };
  assert.equal(nodeSummary(node, ['Pit', '3'], 'leaves', true), '4,800 t ROM coal · 64,000 BCM waste · 120 leaves across, the total on the right');
  assert.equal(nodeSummary(node, ['Pit', '3'], 'children', false), '4,800 t ROM coal · 64,000 BCM waste · its 2 blocks across');
  const insitu = { ...node, fields: [field('Insitu\\Coal\\tonnes', 't', [7000, 3000, 4000])] };
  assert.equal(nodeSummary(insitu, ['Pit', '3'], 'leaves', false), '7,000 t in situ coal · 120 leaves across');
  const one = { ...node, columns: [{ ...node.columns[0], leaves: 1 }], fields: [] };
  // What the Breakdown opens with (0149): 64,000 / 4,800.4 = 13.33, and the child with the most coal off the tree.
  const words = (x, here = null) => nodeLead(x, here).map((s) => s.words).join('');
  const here = { coal: 4800, children: [{ label: 'B1', coal: 1900 }, { label: 'B2', coal: 2900 }] };
  assert.equal(words(node, here), 'Strip 3 holds 4.8 kt of ROM coal under 64.0 kBCM of waste, a strip ratio of 13.33. Block B2 holds the most coal, 2.9 kt.');
  assert.equal(words(node, { ...here, children: here.children.map((c) => ({ ...c, coal: 2400 })) }), 'Strip 3 holds 4.8 kt of ROM coal under 64.0 kBCM of waste, a strip ratio of 13.33.', 'none the most where they are the same');
  const top = { ...node, node: ['Pit'], fields: [field('ROM\\Coal\\tonnes', 't', [9_234_000, 1, 1]), field('ROM\\Waste\\volume', 'm3', [69_800_000, 1, 1])] };
  assert.equal(words(top, { coal: 1, children: [{ label: '1', coal: 1_897_200 }, { label: '2', coal: 1_500_000 }] }), 'This pit holds 9.23 Mt of ROM coal under 69.8 MBCM of waste, a strip ratio of 7.56. Strip 1 holds the most coal, 1,897 kt.');
  assert.match(words({ ...top, node: ['North Pit'] }), /^North Pit holds/);
  assert.match(words({ ...top, node: [] }), /^This table holds/);
  assert.equal(words(insitu), 'Strip 3 holds 7.0 kt of in situ coal.');
  assert.equal(words({ ...node, fields: [field('ROM\\Coal\\tonnes', 't', [5000, 1, 1]), field('Insitu\\Waste\\volume', 'm3', [64000, 1, 1])] }), 'Strip 3 holds 5.0 kt of ROM coal under 64.0 kBCM of waste.', 'no ratio of in situ waste over ROM coal');
  assert.equal(words({ ...node, fields: [field('ROM\\Waste\\volume', 'm3', [64000, 1, 1])] }), 'Strip 3 holds 64.0 kBCM of waste and no coal.');
  assert.equal(words(one), '', 'nothing to say of neither');
  assert.equal(nodeSummary(one, ['Pit', '3', 'B1', 'U', '110'], 'leaves', true), 'a leaf');
  assert.equal(plural('strip'), 'strips');
  assert.equal(plural('bench'), 'benches');
  assert.equal(childWords('strip', '3'), 'Strip 3');
  assert.equal(childWords('block', 'B7'), 'B7');
  const tree = { path: [], children: [{ path: ['Pit'], children: [{ path: ['Pit', '3'], children: [] }] }] };
  assert.deepEqual(nodeAt(tree, ['Pit', '3'])?.path, ['Pit', '3']);
  assert.equal(nodeAt(tree, ['Pit', '9']), null);
  assert.equal(nodeAt(tree, []), tree);
});

test('the node picked as a sentence starts with it, with what it is in from the third level down', () => {
  const levels = ['pit', 'strip', 'block'];
  const called = (...node) => nodeCalled({ node, levels });
  assert.deepEqual([called(), called('Pit'), called('Pit', '3'), called('Pit', '3', 'B1')], ['This table', 'This pit', 'Strip 3', 'Block B1 in strip 3']);
});
