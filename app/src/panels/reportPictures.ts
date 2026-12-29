/**
 * The pictures of the pit a report has (decision 0138, RP5), taken off the view with the run it's played with: one at each of the
 * days the engine asks for, from the view the report has saved or, with none, all of the pit. Kept until what they show changes.
 */
import { type PictureAt, type ProjectSummary, type ReportListed, type ReportPictures, type Rgb, scheduleReportDays, scheduleStartingSurface } from '@/bridge';
import { type PictureView, readView } from '@/viewport/pictureView';
import { MINED_OUT_KEY } from '@/viewport/minedOut';
import type { Viewport } from '@/viewport/Viewport';
import type { Played } from '@/workspace/context';
import { hexOf, inView } from './colourSums';
import { readyGround } from './ScheduleGround';
import { runBasis } from './scheduleRan';

export const PICTURES = 'Pit pictures';

export interface PitNow {
  viewport: Viewport | null;
  played: Played | null;
  summary: ProjectSummary | null;
  sectionOpen: boolean;
  settled: () => Promise<unknown>;
  /** The colours a field's legend has for names. */
  names: (field: string, words: readonly string[]) => Promise<Rgb[]>;
}

/** A dug block left in, as the view draws it. */
const GHOST = '#c3c4c7';
const without = (none: string): ReportPictures => ({ each: [], key: [], none });
const breath = () => new Promise((resolve) => setTimeout(resolve, 0));
let kept: { of: string; run: object; pictures: ReportPictures } | null = null;

/** The units digging at any of the hours, in the colours the pit has them in. */
function digging(played: Played, days: PictureAt[], fills: readonly string[]): ReportPictures['key'] {
  const { units, tasks } = played.results;
  const on = new Set<number>();
  tasks.start.forEach((start, k) => {
    if (!on.has(tasks.unit[k]) && days.some((d) => start <= d.hour && d.hour < tasks.finish[k])) on.add(tasks.unit[k]);
  });
  return [...on].sort((a, b) => a - b).map((u) => ({ words: `${units[u]} digging`, colour: fills[u] }));
}

/** A report's pictures, or why there are none; null where it has none in it. */
export async function reportPictures(schedule: string, report: ReportListed, pit: PitNow): Promise<ReportPictures | null> {
  if (!report.sections.includes(PICTURES)) return null;
  const days = await scheduleReportDays(schedule, report.name);
  const { viewport, played, summary } = pit;
  if (days.length === 0) return null;
  if (!viewport || !summary || !played || played.schedule !== schedule || played.of !== null) return without('the pit is still being made ready');
  if (played.solids === 0) {
    const off = played.solidLayers.map((id) => summary.layers.find((l) => l.id === id)?.name ?? id);
    return without(off.length > 0 ? `its solids are on layers not on show: ${off.join(', ')}` : 'its table has no solids to draw');
  }
  if (pit.sectionOpen) return without('a section is open: close it first');
  const saved = report.view ? readView(report.view) : null;
  if (report.view && !saved) return without(`its view can't be read: ${report.view}`);

  await pit.settled();
  const surface = await scheduleStartingSurface(schedule).catch(() => null);
  const drawn = surface ? summary.objects.find((o) => o.id === surface)?.geometry_key : undefined;
  const name = summary.objects.find((o) => o.id === schedule)?.name ?? '';
  const ground = drawn === undefined ? null : `${schedule}|${runBasis(summary, name)}|${surface}:${drawn}`;
  const of = JSON.stringify([schedule, report.view, days.map((d) => d.hour), ground, summary.layers, summary.display, summary.solid_layers]);
  if (kept?.of === of && kept.run === played.results) return kept.pictures;

  const fills = (await pit.names('Digger', played.results.units)).map(hexOf);
  viewport.colourPlay(fills.map(inView));
  const onGround = ground !== null && !!(await readyGround(viewport, schedule, null, ground));
  const from: PictureView | null = saved ?? viewport.wholePit();
  if (!from) return without('none of its solids are on show');
  const each: ReportPictures['each'] = [];
  // All dug and no ground to show for it, a picture would be blank: its blocks stay in, pale.
  const pale = (d: PictureAt) => !onGround && d.dug === d.of;
  for (const day of days) {
    const { hour } = day;
    // Each on its own turn of the page, so the sheet still answers; the ground on for no longer than its picture.
    await breath();
    const was = viewport.groundShown !== null;
    if (onGround) viewport.showGround(true);
    const url = viewport.takePicture(from, hour, pale(day));
    if (onGround && !was) viewport.showGround(false);
    each.push({ hour, file: url.slice(url.indexOf(',') + 1) });
  }
  const key = digging(played, days, fills);
  if (days.some(pale)) key.push({ words: 'Dug (with no starting surface, the ground left can’t be shown)', colour: GHOST });
  if (onGround) key.push({ words: 'Mined out', colour: MINED_OUT_KEY });
  const pictures = { each, key, none: null };
  kept = { of, run: played.results, pictures };
  return pictures;
}
