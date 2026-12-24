// `--dependency-pad <project.zdp>`: the Dependencies page's lines driven as a planner would (decision 0134, DP3), on the
// synthetic mine of three pits (`testdata/synthetic/several_pits.py`): a page for each set and Between pits; the cursor's
// line drawn on the pit; a mistake said and not written; a line written, counted and undone; a loop named by its lines and
// shown; two places picked on the pit made into a line, on the page it belongs; one pit's lines standing out; a set made,
// given a pit and taken away; the Names page (DP4): South's names taken out, seen dashed and red on the pit, suggested,
// taken and written; a bed named by a click; the table a click away. Its words are the synthetic project's own.
// `--dependency-pad time:<project.zdp>`: opened, a line written and drawn, on any project: counts and timings only. With
// `--pictures <folder>`, the window at each stage.
import { EditorView } from '@codemirror/view';
import type { DockviewApi } from 'dockview-react';
import { openProject, projectSummary, type ProjectSummary, scheduleSetup, setLayerVisible, undo, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { focusPart, pickSchedule } from '../workspace/scheduleSide';
import { showPanel } from '../workspace/Workspace';
import { frames, setValue } from './sidePlayCheck';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const all = <T extends Element = HTMLElement>(selector: string) => [...document.querySelectorAll<T>(selector)];
async function until<T>(get: () => T | null | undefined | false, ms = 10_000): Promise<T | null> {
  for (const from = performance.now(); performance.now() - from < ms; ) {
    const got = get();
    if (got) return got;
    await wait(20);
  }
  return null;
}

const pad = () => q('[data-slot="dependency-pad"]');
const state = () => pad()?.dataset.state ?? '';
const editor = () => EditorView.findFromDOM(q('[data-slot="dependency-text"]')!)!;
const text = () => editor().state.doc.toString();
const lines = () => text().split('\n').filter((l) => l.trim());
/** What's said after each line. */
const said = () => all('[data-slot="dependency-text"] .cm-line').map((l) => l.querySelector('[data-slot="path-pad-said"]')?.textContent ?? '');
const page = () => q('[data-slot="dependency-lines"]')?.dataset.page;
const open = async (set: string) => {
  all<HTMLButtonElement>('[data-slot="dependency-page"]').find((b) => b.dataset.set === set)?.click();
  return until(() => page() === set && pad());
};
const problem = () => q('[data-slot="dependency-problem"]');
const namesPage = () => q('[data-slot="names-page"]');
const namesEditor = () => EditorView.findFromDOM(q('[data-slot="names-text"]')!)!;
const namesText = () => namesEditor().state.doc.toString();
const putNames = (words: string) => {
  const v = namesEditor(), doc = v.state.toText(words);
  v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: doc }, selection: { anchor: doc.length }, userEvent: 'input.paste' });
  v.focus();
};
const beds = () => all<SVGGElement>('[data-slot="name-bed"]');
const wanting = () => beds().filter((b) => b.dataset.wants === 'yes').map((b) => `${b.closest<SVGGElement>('[data-slot="name-stack"]')?.dataset.at} ${b.dataset.word}`);
const suggestions = () => all('[data-slot="names-suggestion"]').map((s) => `${s.dataset.name} = ${s.dataset.place}`);
const openNames = async () => {
  q<HTMLButtonElement>('[data-slot="dependency-names"]')?.click();
  return until(() => namesPage()?.dataset.read === 'yes' && namesPage(), 60_000);
};
const pickBar = () => q('[data-slot="dependency-pick"]');
/** The text set whole, as pasting over it does, the cursor at the end of a line (from 0) or of it all. */
const put = (words: string, row?: number) => {
  const v = editor(), doc = v.state.toText(words);
  v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: doc }, selection: { anchor: row === undefined ? doc.length : doc.line(row + 1).to }, userEvent: 'input.paste' });
  v.focus();
};
const cursor = (row: number) => {
  const v = editor();
  v.dispatch({ selection: { anchor: v.state.doc.line(row + 1).to } });
  v.focus();
};

export async function checkDependencyPad(viewport: Viewport, asked: string, log: (line: string) => void, show: (summary: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pick: (ids: string[]) => void, pictures: boolean) {
  const timing = asked.startsWith('time:');
  const results: Record<string, unknown> = {};
  const failed: string[] = [];
  const expect = (what: string, ok: boolean, got?: unknown) => {
    if (!ok) failed.push(got === undefined ? what : `${what}: ${JSON.stringify(got).slice(0, 700)}`);
    log(`dependency pad: ${ok ? 'ok' : 'FAILED'}: ${what}${ok || got === undefined ? '' : ` ${JSON.stringify(got)}`}`);
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(600);
    await writePicture(`dependency-pad-${name}`, await windowPicture(viewport));
  };
  const api = dock();
  if (!api) return { error: 'no dock' };
  showPanel(api, 'layers');
  let project = await openProject(asked.replace(/^time:/, ''));
  // Its blocks as designed, not a table's own copy of them too.
  const own = project.layers.filter((l) => / solids$/i.test(l.name));
  for (const l of own) if (l.visible) project = await setLayerVisible(l.id, false);
  await show(project);
  const id = project.objects.find((o) => o.kind === 'schedule')!.id;
  showPanel(api, 'schedule');
  pickSchedule(id);
  let t0 = performance.now();
  focusPart(id, 'dependencies');
  const shown = await until(() => pad() && q('[data-slot="dependency-text"] .cm-content'), 60_000);
  results.open_ms = Math.round(performance.now() - t0);
  expect('Dependencies opens on its lines, beside the pit', !!shown && q('[data-slot="schedule-column"]')?.getAttribute('data-beside') === 'yes');
  if (!shown) return { ...results, failed };
  await until(() => said().some((s) => s), 60_000);
  viewport.fitView();
  const changes = async () => (await projectSummary()).log.len;
  const drawn = () => pad()?.dataset.row ?? '';

  if (timing) {
    results.lines = lines().length;
    t0 = performance.now();
    cursor(1);
    await until(() => drawn() && q('[data-slot="dependency-key"]'), 60_000);
    await viewport.nextFrame();
    results.painted_ms = Math.round(performance.now() - t0);
    results.triangles = viewport.triangleCount;
    results.with_it_drawn = await frames(viewport, 4);
    await picture('large-line');
    results.lines_ms = [];
    for (let k = 0; k < Math.min(text().split('\n').length, 8); k++) {
      const was = drawn();
      t0 = performance.now();
      cursor(k);
      if (!(await until(() => drawn() && drawn() !== was && q('[data-slot="dependency-key"]'), 3_000))) continue;
      await viewport.nextFrame();
      (results.lines_ms as number[]).push(Math.round(performance.now() - t0));
      await picture(`large-line-${k + 1}`);
    }
    const was = text();
    t0 = performance.now();
    put(`${was}\nstrips 1 to n, lag 1 day`);
    await until(() => state() !== 'written');
    await until(() => state() === 'written' && said().length === was.split('\n').length + 1 && !!said().at(-1), 60_000);
    // The pause in typing is in it.
    results.written_ms = Math.round(performance.now() - t0);
    results.made = said().at(-1);
    results.text_lines = was.split('\n').length;
    t0 = performance.now();
    const summary = await undo();
    results.undo_engine_ms = Math.round(performance.now() - t0);
    // The view's own catching up isn't waited for, as a planner's undo doesn't.
    const synced = show(summary);
    await until(() => text() === was, 60_000);
    results.undo_text_ms = Math.round(performance.now() - t0);
    await until(() => state() === 'written' && !!said().at(-1), 60_000);
    results.undone_ms = Math.round(performance.now() - t0);
    await synced;
    results.view_ms = Math.round(performance.now() - t0);
    t0 = performance.now();
    await show(summary);
    results.view_again_ms = Math.round(performance.now() - t0);
    expect('undone in one', !!(await until(() => text() === was && state() === 'written', 60_000)), { state: state(), lines: lines().length });
    t0 = performance.now();
    await openNames();
    results.names_read_ms = Math.round(performance.now() - t0);
    await open('');
    t0 = performance.now();
    await openNames();
    results.names_read_again_ms = Math.round(performance.now() - t0);
    results.names_columns = all('[data-slot="name-stack"]').length;
    // Its first coal seam named: written, read again and drawn, the pause in typing in it.
    const seam = beds().find((b) => b.getAttribute('role'))?.dataset.word;
    t0 = performance.now();
    putNames(`First coal: ${seam}`);
    const drawnName = await until(() => /First coal on the pit/.test(document.body.textContent ?? ''), 20_000);
    await viewport.nextFrame();
    results.name_written_and_drawn_ms = drawnName ? Math.round(performance.now() - t0) : null;
    results.with_names_drawn = await frames(viewport, 4);
    await picture('large-names');
    return { ...results, failed };
  }

  // ---- Pages ----
  const pages = all('[data-slot="dependency-page"]').map((b) => b.textContent);
  expect('a page a set, then Between pits', pages.join('|') === 'Coal ahead 1|Strip by strip 1|Benches 1|Between pits 5', pages);
  await open('');
  // Its notes are lines of their own: 1 and 2 the usual two, 4, 6 and 8 what ties the pits.
  const tied = () => [1, 3, 5, 7].map((k) => said()[k] ?? '');
  await until(() => tied().every((s) => s));
  expect('Between pits: every line says what it makes', /672 links/.test(tied()[0]) && /144 links/.test(tied()[1]) && /108 links/.test(tied()[2]) && /96 links/.test(tied()[3]), said());
  const before = lines();
  expect('and reads as it would be said', before[3] === 'North / 1-3 / seam Lower before South / S10 / seam OB' && before[2] === '# South opens once North has three strips out', before);
  // Line 6 is covered in part by lines of its page, said as lines, never the table's rows.
  cursor(5);
  const guide = () => q('[data-slot="dependency-says"]')?.textContent ?? '';
  await until(() => /covered by/.test(guide()));
  expect('what covers a line is named by its line', /72 of its links are covered by line 2, Strip by strip line 2 and its own other links/.test(guide()) && !/row \d/.test(guide()), guide());
  await picture('1-between-pits');
  cursor(3);
  // Lower on North's strips 1 to 3, 24 blocks, and OB on South's S10, 6.
  expect("the cursor's line is drawn on the pit, a colour for each side", !!(await until(() => drawn() === '6' && q('[data-slot="dependency-key"]'))) && /6 leaves wait by it, on 24 more/.test(q('[data-slot="schedule-column"]')?.ownerDocument.body.textContent ?? ''), drawn());
  q<HTMLButtonElement>('[data-slot="dependency-zoom"]')?.click();
  await wait(600);
  await picture('2-line-on-the-pit');
  setValue(q<HTMLSelectElement>('[data-slot="dependency-only-pit"]'), 'East', 'change');
  const faded = await until(() => all('[data-slot="dependency-text"] .cm-path-faded').length >= 1 && all('[data-slot="dependency-text"] .cm-path-faded'));
  expect("only East's lines stand out, the rest faded and still there", !!faded && (faded as HTMLElement[]).length === 2 && /North.*South/.test((faded as HTMLElement[])[1].textContent ?? '') && lines().length === 8, (faded as HTMLElement[] | null)?.map((l) => l.textContent));
  setValue(q<HTMLSelectElement>('[data-slot="dependency-only-pit"]'), '', 'change');

  // ---- A mistake, a line, an undo ----
  let made = await changes();
  const was = text();
  put(`${was}\nNorth / 1 / * / Uper before South / S20 / * / OB`);
  await wait(1200);
  expect('a word the mine hasn\'t is said, and nothing written', state() === 'errors' && (await changes()) === made, { state: state(), said: said().at(-1) });
  await picture('3-mistake');
  put(`${was}\nNorth / 2 / * / Lower before South / S20 / * / OB`);
  await until(() => state() === 'written' && /links/.test(said().at(-1) ?? ''));
  // 8 blocks of North's strip 2 hold 6 of South's S20.
  expect('put right, it is written in one change and counted', (await changes()) === made + 1 && /48 links/.test(said().at(-1) ?? ''), { made: (await changes()) - made, said: said().at(-1) });
  await undo().then(show);
  expect('and undone in one', !!(await until(() => text() === was && state() === 'written')), text());

  // ---- A loop ----
  put(`${was}\nSouth / S10 / * / OB before North / 1 / * / Upper`);
  const loop = await until(() => problem()?.dataset.loop === 'yes' && problem()?.dataset.rows && problem());
  const named = all('[data-slot="dependency-problem-line"]').map((b) => b.textContent);
  expect('a loop says so, naming its lines', !!loop && named.some((n) => /line 4$/.test(n ?? '')) && named.some((n) => /line 9$/.test(n ?? '')), named);
  q<HTMLButtonElement>('[data-slot="dependency-show-loop"]')?.click();
  expect('and is shown on the pit', !!(await until(() => q('[data-slot="dependency-show-loop"]')?.getAttribute('aria-pressed') === 'true')));
  await until(() => q('[data-slot="dependency-loop-zoom"]'));
  q<HTMLButtonElement>('[data-slot="dependency-loop-zoom"]')?.click();
  await wait(600);
  await picture('4-loop');
  await undo().then(show);
  await until(() => text() === was && !problem());
  expect('undone, no loop', !problem());

  // ---- Two places picked ----
  await open('Coal ahead');
  const solid = (name: string) => project.objects.find((o) => o.kind === 'solid' && o.name === name)!.id;
  made = await changes();
  pick([solid('North 5 B1 L'), solid('North 5 B2 L')]);
  await until(() => pickBar()?.dataset.picked === '2');
  await picture('5-first-place');
  q<HTMLButtonElement>('[data-slot="dependency-pick-first"]')?.click();
  await until(() => pickBar()?.dataset.stage === 'then' && pickBar()?.dataset.picked === '0');
  pick([solid('South S40 C1 OB')]);
  await until(() => pickBar()?.dataset.picked === '1');
  await picture('6-second-place');
  const saidPicked = pickBar()?.textContent;
  q<HTMLButtonElement>('[data-slot="dependency-pick-write"]')?.click();
  await until(() => page() === '' && state() === 'written' && /links/.test(said().at(-1) ?? '') && lines().length === 9);
  const drawnPick = await until(() => q('[data-slot="dependency-key"]') && /6 leaves wait by it, on 8 more/.test(document.body.textContent ?? ''));
  expect('and that line is drawn at once', !!drawnPick, drawn());
  q<HTMLButtonElement>('[data-slot="dependency-zoom"]')?.click();
  expect('two places picked are a line, on Between pits as it ties two', lines().at(-1) === 'North / 5 / * / L before South / S40 / * / OB' && /48 links/.test(said().at(-1) ?? '') && (await changes()) === made + 1, { line: lines().at(-1), said: said().at(-1), saidPicked });
  await picture('7-picked-line');
  await undo().then(show);
  await until(() => text() === was);

  // ---- A set ----
  await open('Coal ahead');
  put(`${text()}\nseam: L before South / S50 / * / OB`);
  const stray = await until(() => /South doesn't use this set/.test(said().at(-1) ?? ''));
  expect("a line in a set for a pit that doesn't use it says so", !!stray, said());
  await until(() => state() === 'written' || state() === 'refused');
  if (state() === 'written') await undo().then(show);
  await until(() => lines().length === 1);
  const pits = all<HTMLButtonElement>('[data-slot="dependency-pit"]');
  expect("a pit another set has can't be ticked", pits.length === 3 && pits.filter((p) => p.disabled || p.querySelector('button:disabled')).length === 2, pits.map((p) => p.outerHTML.slice(0, 120)));
  q<HTMLButtonElement>('[data-slot="sets-new"]')?.click();
  await until(() => q('[data-slot="dependency-set-name"] input'));
  setValue(q<HTMLInputElement>('[data-slot="dependency-set-name"] input'), 'Dragline', 'input');
  await wait(50);
  q<HTMLButtonElement>('[data-slot="dependency-set-name"] button[type="submit"]')?.click();
  expect('a set made is its own page, with no pit yet', !!(await until(() => page() === 'Dragline' && /No pit uses it yet/.test(q('[data-slot="dependency-uses"]')?.textContent ?? ''))));
  q<HTMLButtonElement>('[data-slot="dependency-examples"]')?.click();
  await until(() => q('[data-slot="dependency-example"]'));
  await picture('8-new-set');
  q<HTMLButtonElement>('[data-slot="sets-delete"]')?.click();
  expect('and taken away, back on Between pits', !!(await until(() => page() === '' && all('[data-slot="dependency-page"]').length === 4)));

  // ---- Names ----
  await openNames();
  const names = namesText();
  expect('the Names page has a line a name, top down', names === 'Upper: North / U; South / VU1, VU2; South / S70-S100 / K1\nMiddle: North / MD\nLower: North / L; South / VL, K2; East / RL60', names);
  expect('a column for each stretch that goes by its own words, all named', wanting().length === 0 && suggestions().length === 0, { at: all('[data-slot="name-stack"]').map((s) => s.dataset.at), wanting: wanting() });
  await until(() => /shared names on the pit/.test(document.body.textContent ?? ''));
  await until(() => q('[data-slot="names-zoom"]'));
  q<HTMLButtonElement>('[data-slot="names-zoom"]')?.click();
  await wait(600);
  await picture('9-names');
  made = await changes();
  const mark = () => namesPage()?.dataset.state === 'written';
  /** A change typed or clicked, waited for until it's written and the stacks are read again. */
  const wrote = async (then: () => unknown) => {
    await until(() => !mark(), 3_000);
    return until(() => mark() && then());
  };
  putNames('Upper: North / U\nMiddle: North / MD\nLower: North / L; East / RL60');
  const gone = await wrote(() => wanting().length > 0 && wanting());
  expect("South's names taken out: its coal wants names, and no waste does", !!gone && !!(gone as string[]).length && (gone as string[]).every((w) => /^South/.test(w) && / (VU1|VU2|VL|K1|K2)$/.test(w)) && (await changes()) === made + 1, gone);
  // Six strips of three seams and four of two, six blocks each.
  await until(() => /156 leaves want a name, in red/.test(document.body.textContent ?? ''));
  expect('and is counted red on the pit: 156 leaves', /156 leaves want a name, in red/.test(document.body.textContent ?? '') && namesPage()?.dataset.unnamed === '156', namesPage()?.dataset.unnamed);
  results.suggested = suggestions();
  results.unmatched = q('[data-slot="names-unmatched"]')?.textContent ?? '';
  await picture('10-names-missing');
  // A bed named by a click.
  const k1 = beds().find((b) => b.dataset.word === 'K1' && b.dataset.wants === 'yes');
  k1?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
  await until(() => q('[data-slot="names-bed"]')?.dataset.word === 'K1');
  await picture('11-name-a-seam');
  all<HTMLButtonElement>('[data-slot="names-give"]').find((b) => b.dataset.name === 'Upper')?.click();
  const clicked = await wrote(() => /^Upper: North \/ U; South \/ .*K1$/m.test(namesText()) && !wanting().some((w) => / K1$/.test(w)));
  expect('a seam clicked and named goes on its line, and is written', clicked === true && (await changes()) === made + 2, namesText());
  // One seam left without: what's suggested is taken.
  putNames(names.replace(', K2', ''));
  await wrote(() => suggestions().length > 0);
  expect('a seam in the same place in the stack is suggested', suggestions().join('|') === 'Lower = pit: South; seam: K2' && namesPage()?.dataset.unnamed === '24', { suggested: suggestions(), unnamed: namesPage()?.dataset.unnamed });
  await picture('12-name-suggested');
  q<HTMLButtonElement>('[data-slot="names-take-all"]')?.click();
  await wrote(() => wanting().length === 0);
  expect('and taken is a place on its line like any other, one change', namesText().endsWith('Lower: North / L; South / VL; East / RL60; South / K2') && (await changes()) === made + 4, { text: namesText(), changes: (await changes()) - made });
  // A name in use isn't lost: another word for the same places is followed in the lines that use it.
  putNames(names);
  await wrote(() => wanting().length === 0);
  putNames(names.replace(/^Upper:/, 'Top:'));
  await wrote(() => /^Top:/.test(namesText()));
  await open('Coal ahead');
  expect('a name given another word is followed in the dependencies', /seam Middle before strip \+1 \/ seam Top/.test(text()), text());
  await openNames();
  putNames(names);
  await wrote(() => namesText() === names);
  await open('Coal ahead');
  expect('and back', /seam Upper/.test(text()), text());

  q<HTMLButtonElement>('[data-slot="dependency-table"]')?.click();
  expect('the table is a click away', !!(await until(() => q('[data-slot="setup-grid"][data-part="dependencies"], [data-part="dependencies"] [data-slot="setup-row"], [data-slot="rules-show"]'))));
  await picture('13-table');
  expect('the check still passes', (await scheduleSetup(id)).check.every((l) => l.ok || !l.refuses));
  results.failed = failed;
  return results;
}
