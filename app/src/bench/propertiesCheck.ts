// `--properties <project.zdp>`: Properties over the view (decision 0148). Nothing picked, no Properties; one picked, a card
// with its volume first, the view as wide as before; several, their volume in all and a list where a click picks one; a tool
// open, a tag that opens over the view; Fold, Dock and Undock; docked, a tool takes its place and gives it back; a layout
// from before opened with Properties closed; Show in Properties unfolds it. Timed on everything in the project picked too.
// Leaves the layout as it was. With `--pictures <folder>`, the window at each stage. Prints counts, names and timings only.
import type { DockviewApi } from 'dockview-react';
import { objectDetails, objectsAttributes, objectsBounds, openProject, type ProjectSummary, projectSummary, runCommand, solidTable, solidVolumes, writePicture } from '../bridge';
import type { Viewport } from '../viewport/Viewport';
import { dockProperties } from '../workspace/propertiesCard';
import { LAYOUT_KEYS, resetLayout, showPanel, TOOL_DOCK_WIDTH } from '../workspace/Workspace';
import { figure } from '../panels/pickedWords';
import { windowPicture } from './windowPicture';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const q = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector<T>(sel);
async function until<T>(get: () => T | null | undefined | false, ms = 10_000): Promise<T | null> {
  for (let k = 0; k < ms / 20; k++) {
    const got = get();
    if (got) return got;
    await wait(20);
  }
  return null;
}

export async function checkProperties(viewport: Viewport, path: string, log: (line: string) => void, show: (s: ProjectSummary) => Promise<void> | undefined, dock: () => DockviewApi | null, pick: (ids: string[]) => void, pictures: boolean) {
  const api = dock();
  if (!api) return { error: 'no dock' };
  const results: Record<string, unknown> = {};
  const failures: string[] = [];
  const expect = (what: string, ok: boolean, detail?: unknown) => {
    results[what] = detail === undefined ? ok : { ok, detail };
    if (!ok) failures.push(what);
    log(`properties: ${what}: ${ok ? 'yes' : 'NO'}${detail === undefined ? '' : ` (${JSON.stringify(detail)})`}`);
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    await wait(500);
    log(`properties: ${await writePicture(name, await windowPicture(viewport))}`);
  };
  const settle = async () => {
    await wait(250);
    await viewport.nextFrame();
  };
  const canvas = viewport.renderer.domElement;
  const wide = () => canvas.clientWidth;
  const card = () => q('[data-slot="properties-card"]');
  const tag = () => q<HTMLButtonElement>('[data-slot="properties-tag"]');
  const head = () => card()?.querySelector<HTMLElement>('[data-slot="properties-head"]')?.dataset.name ?? null;
  const press = (slot: string) => q<HTMLButtonElement>(`[data-slot="${slot}"]`)?.click();
  const figures = () => q('[data-slot="properties-figures"]')?.textContent ?? '';
  const saved = LAYOUT_KEYS.map((key) => [key, localStorage.getItem(key)] as const);

  try {
    log(`properties: opening ${path}`);
    let summary = await openProject(path);
    // A table made before tables had solids of their own takes its blocks in, so they're on its leaves (decision 0114).
    for (const table of summary.objects.filter((o) => o.kind === 'table' && !o.own_layer && !o.objects_own)) {
      // One with no blocks to take in is refused, and the next is tried.
      const took = await runCommand('table.take_blocks_in', { table: table.id }).catch(() => null);
      if (!took?.record) continue;
      summary = await projectSummary();
      break;
    }
    await show(summary);
    resetLayout(api);
    await settle();
    viewport.fitView();
    pick([]);
    await settle();
    const full = wide();
    expect('nothing picked, there is no Properties and the view reaches the right of the window', !card() && !tag() && !api.getPanel('properties') && canvas.getBoundingClientRect().right >= window.innerWidth - 8, { view: full });
    await picture('properties-1-none');

    // A coal solid of a table's own, with ROM coal to say, where the project has one.
    const solids = summary.objects.filter((o) => o.kind === 'solid');
    let one = solids[0];
    let rom: number | null = null;
    const owned = new Set(summary.objects.map((o) => o.own_layer).filter(Boolean));
    const reads: number[] = [];
    const ownSolids = solids.filter((s) => owned.has(s.layer)).slice(0, 2000);
    const words = await objectsAttributes(ownSolids.map((o) => o.id));
    for (const o of ownSolids.filter((_, k) => String(words[k].material ?? '').toLowerCase() === 'coal').slice(0, 200)) {
      const from = performance.now();
      const t = await solidTable(o.id);
      reads.push(performance.now() - from);
      if (!t) continue;
      one = o;
      rom = t.rom_t;
      if (rom !== null) break;
    }
    results.table_read_ms = reads.length ? Math.round(Math.max(...reads)) : null;
    const m = (await objectDetails(one.id)).measures;
    const volume = m.kind === 'solid' ? m.volume : NaN;
    const asked = performance.now();
    pick([one.id]);
    await until(() => figures().includes(`${figure(volume)} m³`));
    results.one_ms = Math.round(performance.now() - asked);
    await until(() => rom === null || figures().includes('t ROM'));
    expect('one picked, a card at the top right with its volume first', head() === one.name && figures().startsWith(`${figure(volume)} m³`), { figures: figures(), ms: results.one_ms });
    // The large mine's tables have no ROM coal: then none is said.
    expect('and the ROM coal its table has for it', rom === null ? !figures().includes('t ROM') : figures().includes(`${figure(rom)} t ROM`), { project_has_rom: rom !== null });
    const box = card()!.getBoundingClientRect();
    const view = canvas.getBoundingClientRect();
    const marks = q('[data-slot="view-marks"]')?.getBoundingClientRect();
    expect('the card is on the view, which keeps its width', wide() === full && box.right <= view.right && box.left > view.left && Math.round(box.width) === 320, { view: [full, wide()], card: Math.round(box.width) });
    const parts = [...card()!.querySelectorAll<HTMLElement>('[data-slot="properties-fold-part"]')].map((p) => p.dataset.part);
    expect('where it is, its look, attributes, mesh and history are folded', ['where', 'look', 'attributes', 'history'].every((p) => parts.includes(p)) && [...card()!.querySelectorAll('[data-slot="properties-fold-part"]')].every((p) => p.getAttribute('aria-expanded') === 'false'), parts);
    expect('its checks are said in a line', !!q('[data-slot="properties-checks"]')?.textContent, q('[data-slot="properties-checks"]')?.textContent);
    await picture('properties-2-one');

    // Every part unfolded: the card scrolls in itself, off the scale bar and the north arrow, and the next pick keeps them open.
    for (const p of card()!.querySelectorAll<HTMLButtonElement>('[data-slot="properties-fold-part"]')) p.click();
    await settle();
    const tall = card()!.getBoundingClientRect();
    expect('unfolded, it stops above the scale bar', !!marks && tall.bottom <= marks.top, { bottom: Math.round(tall.bottom), marks: Math.round(marks?.top ?? 0) });
    await picture('properties-3-unfolded');
    const second = solids.find((o) => o.id !== one.id)!;
    pick([second.id]);
    await until(() => head() === second.name);
    await settle();
    expect('another picked, the same parts stay unfolded', [...card()!.querySelectorAll('[data-slot="properties-fold-part"]')].every((p) => p.getAttribute('aria-expanded') === 'true'));
    for (const p of card()!.querySelectorAll<HTMLButtonElement>('[data-slot="properties-fold-part"]')) p.click();

    const four = solids.slice(0, 4);
    const held = await solidVolumes(four.map((o) => o.id), 2);
    expect('the volumes come one by one up to the most asked for, the total of all of them', held.solids === 4 && held.each.length === 2 && held.total > (held.each[0] ?? 0) + (held.each[1] ?? 0), { solids: held.solids, each: held.each.length });
    pick(four.map((o) => o.id));
    await until(() => figures().includes(figure(held.total)));
    const rows = () => [...(card()?.querySelectorAll<HTMLButtonElement>('[data-slot="properties-each"] button') ?? [])];
    expect('several picked, their volume in all and each by name with its own', head() === '4 picked' && figures().startsWith(figure(held.total)) && rows().length === 4 && rows().every((r) => r.textContent?.endsWith('m³')), { head: head(), figures: figures() });
    await picture('properties-4-several');
    rows()[2].click();
    expect('a click on a name picks that one alone', !!(await until(() => head() === four[2].name)), head());

    press('properties-fold');
    await settle();
    expect('Fold leaves a tag with its name', !card() && !!tag()?.textContent?.includes(four[2].name), tag()?.textContent);
    pick([one.id]);
    await settle();
    expect('folded, it stays so as the pick changes', !card() && !!tag()?.textContent?.includes(one.name));
    await picture('properties-5-tag');
    pick([]);
    await settle();
    expect('with nothing picked the tag goes too', !card() && !tag());
    pick([one.id]);
    await settle();
    tag()?.click();
    expect('a click on the tag opens it', !!(await until(() => head() === one.name)));

    // A tool open.
    showPanel(api, 'cut');
    await settle();
    expect('a tool open, Properties is folded to its tag', !card() && !!tag());
    await picture('properties-6-tool');
    tag()?.click();
    await until(card);
    expect('its tag opens it over the view, with no Dock while the tool is there', !!card() && !q('[data-slot="properties-dock"]') && !!q('[data-slot="properties-fold"]'));
    showPanel(api, 'surfaces');
    await settle();
    expect('another tool in its place leaves the card as it is', !!card() && !api.getPanel('cut') && !!api.getPanel('surfaces'));
    press('properties-fold');
    await settle();
    expect('Fold puts it back to its tag', !card() && !!tag());
    api.getPanel('surfaces')?.api.close();
    await settle();
    expect('the tool closed, the card is back and the view has its width', !!card() && wide() === full, { view: [full, wide()] });

    // Asked for by Show in Properties and Find a command.
    press('properties-fold');
    await settle();
    showPanel(api, 'properties');
    await settle();
    expect('Show in Properties unfolds it', !!card() && !api.getPanel('properties'));

    // Docked.
    press('properties-dock');
    await settle();
    const docked = () => q('[data-slot="properties-docked"]');
    expect('Dock puts it at the side at its width, the view beside it', !card() && !tag() && !!docked() && api.getPanel('properties')?.group.api.width === TOOL_DOCK_WIDTH && wide() <= full - TOOL_DOCK_WIDTH + 2, { view: wide(), dock: api.getPanel('properties')?.group.api.width });
    await picture('properties-7-docked');
    const beside = wide();
    pick([]);
    await settle();
    expect('docked, it stays with nothing picked and says what to do', !!docked()?.textContent?.includes('Pick something in the view') && wide() === beside);
    await picture('properties-8-docked-none');
    pick([one.id]);
    showPanel(api, 'cut');
    await settle();
    expect('docked, a tool takes its place at the same width and leaves the tag on the view', !api.getPanel('properties') && !!tag() && wide() === beside, { view: [beside, wide()] });
    api.getPanel('cut')?.api.close();
    await settle();
    await settle();
    expect('the tool closed, it is back at the side', !!docked() && !card() && !tag() && wide() === beside, { view: [beside, wide()] });
    press('properties-undock');
    await settle();
    expect('Undock puts it back over the view', !docked() && !!card() && wide() === full, { view: [full, wide()] });
    dockProperties(true);
    await settle();
    api.getPanel('properties')?.api.close();
    await settle();
    expect('closed by its tab, it is undocked', !docked() && !!card() && localStorage.getItem(LAYOUT_KEYS[2]) === '0');

    // Everything picked: what a box round the whole pit asks for.
    // Each part timed alone first, so a slow one is named.
    const ids = summary.objects.map((o) => o.id);
    const timed = async (work: () => Promise<unknown>) => {
      const from = performance.now();
      await work();
      return Math.round(performance.now() - from);
    };
    const parts_ms = { volumes: await timed(() => solidVolumes(ids, 50)), bounds: await timed(() => objectsBounds(ids)) };
    const all = performance.now();
    pick(ids);
    await until(() => head()?.endsWith('picked'), 180_000);
    const headed = Math.round(performance.now() - all);
    await until(() => /\d m³ in all|\dm³ in all/.test(figures()) && head()?.endsWith('picked'), 60_000);
    results.all = { objects: summary.objects.length, solids: solids.length, ms: Math.round(performance.now() - all), head_ms: headed, ...parts_ms };
    expect('everything picked, their volume in all is there', head() === `${summary.objects.length.toLocaleString('en-AU')} picked`, results.all);
    pick([]);
  } finally {
    resetLayout(api);
    for (const [key, value] of saved) value === null ? localStorage.removeItem(key) : localStorage.setItem(key, value);
  }
  return { ...results, failures };
}
