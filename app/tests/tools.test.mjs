// The one tool list (decision 0076, workstream 4): every tool once, in one stage, doing something that exists: a panel
// in the panel list, an action, and where it names an engine command, one the engine has. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { ALWAYS_ROW, sideOfStage, PROJECT_MENU, itemTools, EDIT_ROW, chordTools, choiceTool, choiceWords, findGroups, findScore, findWords, inUse, menuTools, menuWords, panelTool, rowName, ROWS, rowTools, STAGES, stageTools, stepTools, tipOf, toolByKey, TOOLS } from '../src/tools.ts';
import { rememberSide, rememberStage, sideOf, stageOf } from '../src/workspace/stage.ts';
import { PANELS, panelSide } from '../src/workspace/panels.ts';
import { CANVAS_TOOLS } from '../src/panels/workflowTools.ts';

/** Every command the engine names: `const NAME: &'static str = "…";` under crates/zd-commands. */
function engineCommands() {
  const names = new Set();
  const walk = (folder) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const path = join(folder, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.name.endsWith('.rs')) for (const m of readFileSync(path, 'utf8').matchAll(/const NAME: &'static str = "([a-z_.]+)";/g)) names.add(m[1]);
    }
  };
  walk(join(import.meta.dirname, '..', '..', 'crates', 'zd-commands', 'src'));
  return names;
}

test('every tool is listed once, in one stage', () => {
  const keys = TOOLS.map((t) => t.key);
  assert.equal(new Set(keys).size, keys.length, 'a key twice');
  const stages = new Set([...STAGES.map((s) => s.id), 'project', 'tables', 'schedule', 'always']);
  for (const tool of TOOLS) assert.ok(stages.has(tool.stage), `${tool.key} is in ${tool.stage}, which is no stage`);
  for (const id of [...STAGES.map((s) => s.id), 'project', 'tables', 'schedule']) assert.ok(stageTools(id).length > 0, `${id} has no tools`);
  // The Design side's groups, a ribbon tab each (decision 0108).
  assert.equal(STAGES.map((s) => s.title).join(' · '), 'Strings · Walls · Surfaces · Solids · Geology');
});

test('every tool opens a panel that exists or names an action, and says what it does', () => {
  const panels = new Set(PANELS.map((p) => p.id));
  for (const tool of TOOLS) {
    assert.ok(tool.panel || tool.action, `${tool.key} does nothing`);
    assert.ok(!(tool.panel && tool.action), `${tool.key} both opens a panel and names an action`);
    if (tool.panel) assert.ok(panels.has(tool.panel), `${tool.key} opens ${tool.panel}, which is no panel`);
    assert.ok(tool.label.trim() && tool.tip.trim(), `${tool.key} has no name or no line`);
    if (tool.mode) assert.ok(tool.panel, `${tool.key} sets a panel it doesn't open`);
  }
});

test('every command a tool names is one the engine has', () => {
  const commands = engineCommands();
  assert.ok(commands.size > 50, `only ${commands.size} commands found in the engine's sources`);
  const named = TOOLS.filter((t) => t.command);
  assert.ok(named.length > 30);
  for (const tool of named) assert.ok(commands.has(tool.command), `${tool.key} names ${tool.command}, which the engine doesn't have`);
});

test('every panel has one tool that opens it as it stands, under its own name', () => {
  for (const panel of PANELS) {
    assert.equal(TOOLS.filter((t) => t.key === panel.id).length, 1, panel.id);
    assert.equal(panelTool(panel.id).label, panel.title);
    assert.equal(panelTool(panel.id).mode, undefined);
  }
  assert.throws(() => panelTool('nothing'));
});

test('every row holds tools that exist, named in words, and each tool is on one row only', () => {
  const rowIds = [...STAGES.map((s) => s.id), 'tables'];
  const check = (id, items) => {
    for (const item of items) {
      if (item === '|') continue;
      if (typeof item === 'string') {
        assert.ok(toolByKey(item), `${id} row: no tool ${item}`);
        assert.ok(rowName(toolByKey(item)).length <= 22, `${item}: a long name for a row`);
        assert.ok(toolByKey(item).icon, `${item} has no picture for its row`);
      } else {
        assert.ok(item.label && item.tip && (item.menu || item.keys?.length), `${id} row: a menu with nothing in it`);
        for (const key of item.keys ?? []) assert.ok(toolByKey(key)?.menu, `${id} row, ${item.label}: ${key} has no words for a menu`);
      }
    }
    assert.notEqual(items[0], '|');
    assert.notEqual(items.at(-1), '|');
  };
  for (const id of rowIds) {
    assert.ok(ROWS[id].length > 0, id);
    check(id, ROWS[id]);
  }
  check('edit', EDIT_ROW);
  // Each tool on one row (decision 0108): no tool on two groups' rows, nor on a row and the edit tools at its end.
  const placed = [...rowIds.flatMap((id) => ROWS[id]), ...EDIT_ROW].filter((i) => typeof i === 'string' && i !== '|');
  assert.deepEqual(placed.filter((k, n) => placed.indexOf(k) !== n), [], 'a tool on two rows');
  const names = (items) => items.filter((i) => typeof i === 'string' && i !== '|').map((key) => rowName(toolByKey(key)));
  assert.deepEqual(names(ROWS.strings), ['Offset', 'Number across', 'Polygons from lines', 'Set grade', 'Set elevation', 'Drape', 'Project', 'Split', 'Trim', 'Extend', 'Clip', 'Union', 'Join', 'Round corners', 'Smooth', 'Filter', 'Densify', 'At crossings', 'Reverse', 'Close', 'Where they meet', 'Contours', 'Outline', 'Section strings']);
  assert.deepEqual(names(ROWS.walls), ['Face design', 'Builder', 'Rebuild from here', 'Ramp', 'Join faces']);
  assert.deepEqual(names(ROWS.surfaces), ['Compare', 'Merge', 'Trim plan', 'Triangulate', 'Surface between']);
  assert.deepEqual(names(ROWS.solids), ['Between surfaces', 'Strips by faces', 'By surface or RL', 'By seams', 'By benches', 'By blocks', 'Objects table', 'Repair', 'New table']);
  assert.deepEqual(names(ROWS.geology), ['Import seam grids', 'Suggest definition', 'Build seam model', 'Relink geology', 'Interrogate', 'Compare blocks']);
  // The Tables side's list down the chain (decision 0108, workstream 4), then the side's own panel; the schedule has a
  // side of its own (decision 0123).
  assert.deepEqual(names(ROWS.tables), ['Table', 'Library', 'Tables side']);
  assert.deepEqual(names(EDIT_ROW), ['Move', 'Rotate', 'Mirror', 'Delete']);
  // The project menu: the project's files, Open, Import and Export as menus within it, and the machine's settings.
  assert.deepEqual(names(PROJECT_MENU), ['New', 'Save as', 'Licence', 'View controls']);
  assert.deepEqual(PROJECT_MENU.filter((i) => typeof i !== 'string').map((m) => m.label), ['Open', 'Import', 'Export']);
});

test("a group's tools are on its row, but for the few reached another way", () => {
  const elsewhere = [];
  for (const id of [...STAGES.map((s) => s.id), 'tables']) {
    const onRow = new Set(rowTools(id).map((t) => t.key));
    for (const tool of stageTools(id)) if (!onRow.has(tool.key)) elsewhere.push(tool.key);
  }
  // Build a step is what Builder opens on, listed for the canvas; Cut solids, Strings, Strings from surfaces, Surfaces and
  // Reserves as they stand are in the Panels menu, their choices on the rows; so is the Tables panel under the view, its
  // Objects table on the Solids row. A table's Parameters and its grid (Results) open inside the table (decision 0112).
  assert.deepEqual(elsewhere.sort(), ['builder:step', 'cut', 'from_surfaces', 'params', 'reserves', 'restable', 'results', 'strings', 'surfaces']);
  // A row shows a tool of another group only through its menus: the Solids row's own imports and exports are the
  // project menu's too.
  const visiting = [...STAGES.map((s) => s.id), 'tables'].flatMap((id) => rowTools(id).filter((t) => t.stage !== id && t.stage !== 'always').map((t) => `${id}: ${t.key}`));
  assert.deepEqual([...new Set(visiting)].sort(), []);
  // Everything in the project menu belongs to the project, or is an import or export of one of the groups.
  const menu = itemTools(PROJECT_MENU);
  for (const tool of menu) assert.ok(tool.stage === 'project' || tool.menu?.in === 'import' || tool.menu?.in === 'export' || tool.menu?.in === 'open', tool.key);
});

test('every tool on the old one row is one click from its group or side, and every import and export from the project menu', () => {
  const opens = (row, panel) => ROWS[row].some((item) => typeof item === 'string' && item !== '|' && toolByKey(item).panel === panel);
  assert.ok(opens('walls', 'face') && opens('walls', 'builder'));
  assert.ok(opens('solids', 'cut') && opens('solids', 'restable'));
  assert.ok(opens('geology', 'reserves'));
  assert.ok(['case', 'dataflows'].every((item) => opens('tables', item)));
  // The schedule is a side of its own, one click on the switch (decision 0123).
  assert.equal(toolByKey('schedule').stage, 'schedule');
  assert.deepEqual(ALWAYS_ROW, ['workflow']);
  const project = new Set(itemTools(PROJECT_MENU).map((t) => t.key));
  for (const tool of [...menuTools('open'), ...menuTools('import'), ...menuTools('export')]) assert.ok(project.has(tool.key), tool.key);
  assert.equal(tipOf(toolByKey('cut')), 'Cut solids: into strips by faces, by a surface, grid or RL, or one between two surfaces');
  assert.equal(tipOf(toolByKey('project.save')), 'Save (Ctrl+S)');
  assert.equal(tipOf(toolByKey('edit.undo')), 'Undo (Ctrl+Z)');
  assert.equal(tipOf(toolByKey('cut:seams')), "Cuts solids by the seam model's horizons, in one run.");
});

test('a tool is on a side: the Tables side its own, Design the groups, the project menu and what is always there either', () => {
  assert.equal(sideOfStage('tables'), 'tables');
  assert.equal(sideOfStage('schedule'), 'schedule');
  for (const { id } of STAGES) assert.equal(sideOfStage(id), 'design');
  assert.equal(sideOfStage('project'), null);
  assert.equal(sideOfStage('always'), null);
  for (const p of PANELS) {
    const tool = panelTool(p.id);
    const side = sideOfStage(tool.stage);
    if (p.side === 'tables') assert.equal(side, 'tables', `${p.id} is a Tables panel, its tool on Tables`);
    if (p.side === 'schedule') assert.equal(side, 'schedule', `${p.id} is the Schedule side's panel, its tool on Schedule`);
    if (!p.side && side) assert.equal(side, 'design', `${p.id} is a Design panel, its tool on Design`);
  }
  assert.deepEqual(PANELS.filter((p) => p.side).map((p) => `${p.id} ${p.side}`), ['tables tables', 'schedule schedule', 'case tables', 'dataflows tables', 'params tables', 'results tables']);
  assert.equal(panelSide('case'), 'tables');
  assert.equal(panelSide('restable'), 'design', 'the Objects table under the view; the Tables side has its own');
  assert.equal(panelSide('builder'), 'design');
});

test("the tool in use is its panel's own, or the one for what the panel is set to", () => {
  assert.ok(inUse(toolByKey('restable'), undefined));
  assert.ok(inUse(toolByKey('restable:objects'), 'objects') && !inUse(toolByKey('restable:objects'), 'reserves'), 'Objects table is in use while the Tables tab shows the objects');
  assert.ok(inUse(toolByKey('cut:seams'), 'seams'));
  assert.ok(!inUse(toolByKey('cut:seams'), 'strips'));
  assert.ok(!inUse(toolByKey('cut:join_faces'), 'strips'), 'Join faces opens Cut solids at strips, but is not the strips tool');
  assert.ok(!inUse(toolByKey('builder:rebuild'), undefined));
  assert.ok(inUse(toolByKey('strings:offset'), 'offset') && !inUse(toolByKey('strings:offset'), 'drape'));
  assert.ok(inUse(toolByKey('strings'), 'drape'), 'a panel as it stands is in use whatever it is set to');
  assert.ok(!inUse(toolByKey('project.save'), undefined));
});

test('the group and the side are remembered a project: Strings and Design for one never opened', () => {
  const held = new Map();
  const storage = { getItem: (k) => held.get(k) ?? null, setItem: (k, v) => held.set(k, v) };
  assert.equal(stageOf('D:/pits/a.zdp', storage), 'strings');
  rememberStage('D:/pits/a.zdp', 'solids', storage);
  rememberStage(null, 'walls', storage);
  rememberStage('D:/pits/b.zdp', 'geology', storage);
  assert.equal(stageOf('D:/pits/a.zdp', storage), 'solids');
  assert.equal(stageOf('D:/pits/b.zdp', storage), 'geology');
  assert.equal(stageOf(null, storage), 'walls');
  rememberStage('D:/pits/a.zdp', 'surfaces', storage);
  assert.equal(stageOf('D:/pits/a.zdp', storage), 'surfaces');
  assert.equal(JSON.parse(held.get('zd.ribbon.stage.v1')).length, 3, 'a project once');
  // A project left on a stage there no longer is (Project, Reserves) opens on Strings.
  held.set('zd.ribbon.stage.v1', '[["x","reserves"],["y","project"],"junk"]');
  assert.equal(stageOf('x', storage), 'strings');
  assert.equal(stageOf('y', storage), 'strings');
  held.set('zd.ribbon.stage.v1', 'not json');
  assert.equal(stageOf('x', storage), 'strings');

  assert.equal(sideOf('D:/pits/a.zdp', storage), 'design');
  rememberSide('D:/pits/a.zdp', 'tables', storage);
  rememberSide('D:/pits/b.zdp', 'design', storage);
  assert.equal(sideOf('D:/pits/a.zdp', storage), 'tables');
  assert.equal(sideOf('D:/pits/b.zdp', storage), 'design');
  // Both, remembered before it was taken out (decision 0109), opens on Design.
  held.set('zd.side.v1', '[["D:/pits/c.zdp","both"]]');
  assert.equal(sideOf('D:/pits/c.zdp', storage), 'design');
  held.set('zd.side.v1', '[["x","sideways"]]');
  assert.equal(sideOf('x', storage), 'design', 'a side that is none is not kept');
});

test('the menus read top to bottom as they always have', () => {
  const words = (menu) => menuTools(menu).map((t) => t.menu.name ?? t.label);
  assert.deepEqual(words('open'), ['A project (.zdp)…', 'An older project folder (.zdproj)…']);
  assert.deepEqual(words('import'), [
    'Surfaces…',
    'Vulcan grid…',
    'Strings…',
    'A zip or files…',
    'A folder…',
    'A zip or files…',
    'A folder…',
    'Deswik drawing (.dcf)…',
    'Spry project (.spry)…',
    'A table (CSV)…',
    'Suggest a stack definition (CSV)…',
    'Build and check from a definition…',
    'Relink geology…',
  ]);
  assert.deepEqual(words('export'), ['Selected to DXF…', 'Selected strings to CSV…', 'Selected solids to a zip…', 'Everything visible to DXF…', 'Visible strings to CSV…', 'Visible solids to a zip…']);
  for (const menu of ['open', 'import', 'export']) {
    const places = menuTools(menu).map((t) => t.menu.at);
    assert.equal(new Set(places).size, places.length, `two tools at one place in ${menu}`);
  }
  // The solids sit together in a menu within Import, the repaired ones under their heading; rules where they were.
  const imports = menuTools('import');
  assert.deepEqual(imports.filter((t) => t.menu.under).map((t) => t.menu.at), [4, 5, 6, 7]);
  assert.equal(imports.find((t) => t.menu.heading === 'Repaired as they come in').key, 'import.solids_repaired');
  assert.deepEqual(imports.filter((t) => t.menu.rule).map((t) => t.key), ['import.solids_repaired', 'import.deswik', 'seam.suggest']);
  assert.equal(imports.find((t) => t.menu.heading === 'Seam model').key, 'seam.suggest');
});

test('a menu item says how many it would take, past one', () => {
  const dxf = toolByKey('export.selected_dxf');
  assert.equal(menuWords(dxf, 0), 'Selected to DXF…');
  assert.equal(menuWords(dxf, 1), 'Selected to DXF…');
  assert.equal(menuWords(dxf, 3), 'Selected to DXF (3)…');
  assert.equal(menuWords(toolByKey('project.save'), null), 'Save');
  // A kind selected is what an export takes; Delete takes whatever is selected, from its key.
  for (const tool of TOOLS.filter((t) => t.needs?.startsWith('selected-'))) assert.equal(tool.menu?.in, 'export', tool.key);
  assert.equal(toolByKey('edit.delete').shortcut, 'Delete');
});

test("a panel's choices take their names and their lines from the list", () => {
  const cut = choiceWords('cut', ['strips', 'seams', 'benches', 'polygons', 'cut', 'between']);
  assert.deepEqual(Object.values(cut.labels), ['Strips by faces', 'By seams', 'By benches', 'By blocks', 'By surface or RL', 'Between surfaces']);
  assert.equal(cut.lines.seams, "Cuts solids by the seam model's horizons, in one run.");
  const reserves = choiceWords('reserves', ['interrogate', 'compare']);
  assert.deepEqual(Object.values(reserves.labels), ['Interrogate', 'Compare']);
  // A line at a panel's head is a sentence short enough for the 400 px tool dock (the shell bench measures it on screen).
  const stringModes = ['offset', 'number_across', 'polygons_from_lines', 'set_grade', 'set_elevation', 'drape', 'project', 'split', 'trim', 'extend', 'clip', 'polygon_boolean', 'join', 'fillet', 'smooth', 'filter', 'reverse', 'set_closed', 'surface_between', 'ramp_polygon'];
  const strings = choiceWords('strings', stringModes);
  assert.deepEqual(Object.values(strings.labels), ['Offset', 'Number across', 'Polygons from lines', 'Set grade', 'Set elevation', 'Drape', 'Project', 'Split', 'Trim', 'Extend', 'Clip', 'Union, overlap or difference', 'Join', 'Round corners', 'Smooth', 'Filter', 'Reverse', 'Close', 'Surface between strings', 'Ramp from a start']);
  // The one that makes a surface is named for what it makes, as a solid between surfaces is.
  for (const mode of stringModes) assert.equal(choiceTool('strings', mode).command, mode === 'surface_between' ? 'surface.between_strings' : `string.${mode}`, 'a string tool is named for its command');
  for (const line of [...Object.values(cut.lines), ...Object.values(reserves.lines), ...Object.values(strings.lines)]) assert.ok(line.endsWith('.') && line.length <= 62, line);
  assert.equal(choiceTool('cut', 'polygons').command, 'solid.cut_by_polygons');
  assert.throws(() => choiceTool('cut', 'nothing'));
});

test('Find a command lists every tool once, under its own name, a stage at a time', () => {
  const groups = findGroups();
  assert.deepEqual(groups.map((g) => g.title), ['Project', 'Strings', 'Walls', 'Surfaces', 'Solids', 'Geology', 'Tables', 'Schedule', 'Always there']);
  const keys = groups.flatMap((g) => g.tools.map((t) => t.key));
  assert.deepEqual([...keys].sort(), TOOLS.map((t) => t.key).sort());
  // A tool is found and picked by its name, so no two tools share one.
  const names = TOOLS.map((t) => t.label.toLowerCase());
  assert.deepEqual(names.filter((n, k) => names.indexOf(n) !== k), []);
  const words = findWords(toolByKey('cut:polygons'));
  assert.ok(words.includes('Solids') && words.includes('solid.cut_by_polygons') && words.some((w) => w.includes('polygons')));
  assert.ok(findWords(toolByKey('import.solids')).includes('A zip or files…'));
  assert.ok(findWords(toolByKey('workflow')).includes('Always there'));
  // The view's tools are in the list for it, each with its key.
  assert.deepEqual(TOOLS.filter((t) => t.key.startsWith('view.')).map((t) => `${t.label} ${t.shortcut ?? ''}`.trim()), ['Select', 'Draw string NS', 'Snap S', 'Plan or 3D T', 'Orthographic or perspective P', "Zoom to what's selected F", 'Zoom to everything E', 'Section 2', 'Measure distance M']);
});

test('Find a command matches whole words typed, a name first, then a stage or command, then what a tool does', () => {
  const found = (typed) =>
    TOOLS.map((t) => [t.key, findScore(t, typed)])
      .filter(([, score]) => score > 0)
      .sort((a, b) => b[1] - a[1])
      .map(([key]) => key);
  assert.deepEqual(found('seams'), ['cut:seams']);
  assert.equal(found('seam')[0], 'cut:seams');
  assert.ok(['import.vulcan_grid', 'seam.build', 'reserves:interrogate'].every((key) => found('seam').includes(key)));
  assert.deepEqual(found('polygons'), ['strings:polygons_from_lines', 'cut:polygons', 'strings:polygon_boolean']);
  assert.deepEqual(found('solid.cut_by_benches'), ['cut:benches']);
  assert.equal(found('distance')[0], 'view.measure', 'found by what a planner would type');
  assert.equal(found('measure')[0], 'view.measure');
  // Both take the solids selected: to a zip, a DXF each, and with everything else selected into one DXF.
  assert.deepEqual(found('selected solids'), ['export.selected_solids', 'export.selected_dxf']);
  assert.equal(found('plan or 3d')[0], 'view.plan');
  assert.equal(found('PLAN')[0], 'view.plan', 'capitals or not');
  assert.ok(['import.vulcan_grid', 'seam.suggest', 'seam.build', 'seam.relink'].every((key) => found('geology').includes(key)));
  assert.equal(found('geology')[0], 'seam.relink', 'a name before a stage');
  assert.deepEqual(found('ctrl+s'), ['project.save']);
  assert.deepEqual(found('no such tool'), []);
  assert.equal(found('').length, TOOLS.length, 'nothing typed: every tool');
  // Nothing from scattered letters: "spry" is Spry, not strip or every tool with those letters somewhere.
  assert.ok(found('spry').every((key) => ['import.spry', 'reserves', 'reserves:compare', 'viewcontrols'].includes(key)), found('spry').join());
  assert.equal(found('mouse')[0], 'viewcontrols', "Spry's mouse layout or ours, found by the word");
});

test('the canvas lists the tools that add a step, as the list has them', () => {
  assert.deepEqual(CANVAS_TOOLS.map((t) => t.key), stepTools().map((t) => t.key));
  assert.deepEqual(CANVAS_TOOLS.map((t) => `${t.group}: ${t.label}`), [
    'Strings: Offset',
    'Strings: Number across',
    'Strings: Polygons from lines',
    'Strings: Set grade',
    'Strings: Set elevation',
    'Strings: Drape',
    'Strings: Project',
    'Strings: Split',
    'Strings: Trim',
    'Strings: Extend',
    'Strings: Clip',
    'Strings: Union, overlap or difference',
    'Strings: Join',
    'Strings: Round corners',
    'Strings: Smooth',
    'Strings: Filter',
    'Strings: Densify',
    'Strings: Vertices at crossings',
    'Strings from surfaces: Where surfaces meet',
    'Strings from surfaces: Contours',
    'Strings from surfaces: Outline',
    'Strings from surfaces: Section to strings',
    'Strings: Reverse',
    'Strings: Close',
    'Builder: Build a step',
    'Strings: Surface between strings',
    'Surfaces: Compare surfaces',
    'Surfaces: Merge surfaces',
    'Surfaces: Trim in plan',
    'Surfaces: Triangulate',
    'Cut solids: Between surfaces',
    'Cut solids: Strips by faces',
    'Cut solids: By surface or RL',
    'Cut solids: By seams',
    'Cut solids: By benches',
    'Cut solids: By blocks',
    'Reserves: Interrogate',
    'Move and copy: Move',
    'Move and copy: Rotate',
    'Move and copy: Mirror',
  ]);
  for (const tool of stepTools()) assert.ok(tool.command && tool.panel && tool.step.takes, tool.key);
});

test('a two-letter shortcut never starts with a key that is a shortcut on its own (decision 0080)', () => {
  const chords = chordTools();
  assert.equal(chords.get('NS')?.key, 'view.draw', 'NS draws a new string');
  // Every single key the app takes: the tool list's, and Z, held to turn.
  const single = new Set([...TOOLS.flatMap((t) => (t.shortcut && t.shortcut.length === 1 ? [t.shortcut.toUpperCase()] : [])), 'Z']);
  for (const [keys, tool] of chords) assert.ok(!single.has(keys[0]), `${tool.key}'s ${keys} starts with ${keys[0]}, a shortcut on its own`);
  for (const tool of TOOLS) if (tool.shortcut && /^[A-Z]+$/.test(tool.shortcut)) assert.ok(tool.shortcut.length <= 2, `${tool.key}'s ${tool.shortcut} is more than two letters`);
});
