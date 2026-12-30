// A run you can see (decision 0121, decision 9; ws5), at the end of `--fields` on the demo's Base table: its own
// assumptions' loss settings raised and saved, then Run from the ribbon: the line says what changed (ROM coal before →
// after, the leaves changed, the balance), each changed number shows its difference under it, Changed only narrows the
// tree and the columns, and Put it back takes the Run back. The setting is undone after. Prints counts only.
import { tablePart } from './tablePart';
import { objectDetails, type ProjectSummary, projectSummary, runCommand, undo } from '../bridge';
import { runOf } from '../panels/tableRuns';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
async function until<T>(get: () => T | null | undefined | false, ms = 10_000): Promise<T | null> {
  for (let k = 0; k < ms / 100; k++) {
    const got = get();
    if (got) return got;
    await wait(100);
  }
  return null;
}
type Expect = (what: string, ok: boolean, detail?: unknown) => void;

export async function checkRunSeen(table: string, within: string, summary: ProjectSummary, expect: Expect, picture: ((name: string) => Promise<void>) | null) {
  const panel = () => document.querySelector<HTMLElement>(within);
  const q = (sel: string) => tablePart(table, sel);
  const assumptions = summary.objects.find((o) => o.name === 'Reserves assumptions (Reserves Base)');
  if (!assumptions) return expect('run seen: the Base table has its assumptions', false);
  const details = await objectDetails(assumptions.id);
  if (details.measures.kind !== 'parameter_table') return expect('run seen: the assumptions are a parameter table', false);
  const t = details.measures.parameters;
  // Every loss setting a little higher, so coal goes to waste in each block.
  const losses = t.columns.filter((c) => !c.text && /loss/.test(c.name)).map((c) => c.name);
  const raised = { ...t, rows: t.rows.map((r) => ({ ...r, values: Object.fromEntries(Object.entries(r.values).map(([k, v]) => [k, losses.includes(k) && typeof v === 'number' ? v + 0.1 : v])) })) };
  let error: string | null = null;
  try {
    await runCommand('parameters.save', { table: assumptions.id, name: assumptions.name, content: raised });
  } catch (e) {
    error = String(e).slice(0, 120);
  }
  expect('run seen: the loss settings raised and saved', error === null && losses.length > 0, { losses: losses.length, error });
  if (error) return;
  await wait(800);

  const revisionOf = async () => (await projectSummary()).objects.find((o) => o.id === table)?.revision ?? null;
  const ranAt = await revisionOf();
  q('[data-slot="table-run"]')?.click();
  const line = await until(() => q('[data-slot="table-run-changed"]'), 120_000);
  const words = line?.textContent ?? '';
  const leaves = Number(line?.dataset.leaves ?? 0);
  expect('after Run a line says what changed: ROM coal before → after, the leaves changed, the balance', /ROM coal [\d,.]+ → [\d,.]+ t/.test(words) && leaves > 0 && /leaves changed/.test(words) && /balance/.test(words), {
    leaves,
    parts: words.split(';').length,
    revisions: [ranAt, await revisionOf()],
    kept: runOf(table),
  });
  const diffs = await until(() => panel()?.querySelectorAll('[data-slot="cell-diff"]').length, 10_000);
  expect('each changed number shows its difference under it', (diffs ?? 0) > 0, { diffs });
  panel()?.querySelector('[data-slot="cell-diff"]')?.scrollIntoView({ block: 'center' });
  await wait(300);
  await picture?.('run-seen');

  // Changed only: no more columns than before, every one a changed leaf or above one.
  const columns = () => panel()?.querySelectorAll('[data-slot="reserves-breakdown"] th[data-node]').length ?? 0;
  const all = columns();
  // It's on the Home row.
  tablePart(table, '[data-ribbon-tab="home"]')?.click();
  await until(() => q('[data-slot="changed-only"]'), 5_000);
  q('[data-slot="changed-only"]')?.click();
  await wait(800);
  const only = columns();
  expect('Changed only keeps the changed nodes across, and the tree', only > 0 && only <= all && q('[data-slot="changed-only"]')?.getAttribute('data-state') === 'checked', { all, only });
  q('[data-slot="changed-only"]')?.click();
  await wait(300);

  // Put it back: the Run taken back, its line and differences gone.
  const runRevision = (await projectSummary()).objects.find((o) => o.id === table)?.revision;
  q('[data-slot="table-put-back"]')?.click();
  const gone = await until(() => !q('[data-slot="table-run-changed"]') && !panel()?.querySelector('[data-slot="cell-diff"]'), 15_000);
  const backRevision = (await projectSummary()).objects.find((o) => o.id === table)?.revision;
  expect('Put it back takes the Run back, and its differences go', !!gone && backRevision !== undefined && runRevision !== undefined && backRevision < runRevision, { from: runRevision, to: backRevision });
  await undo();
}
