/**
 * The Report sheet of Reporting (decision 0138, RP4; agreed on its picture, 28 December): a scenario's reports down the side, what
 * goes in the one picked ticked and put in order, and beside them the page or the workbook as it would be made now. Make writes it
 * in the project's reports folder and opens it. The engine makes the preview as it makes the file, so the sheet works out no
 * figure of its own.
 */
import { ArrowDown, ArrowUp, Camera, Copy, FileSpreadsheet, FileText, Files, Maximize, Play, Plus, Trash2 } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { type BookCell, type BookSheet, makeScheduleReport, openReport, type ReportFile, type ReportListed, type ReportPictures, type ReportPreview, type ReportsListed, scheduleReportFiles, scheduleReportList, scheduleReportPage, scheduleReportSheets, type ScheduleSetupView, scheduleSetup } from '@/bridge';
import { Check, Choice, ok, PanelButton, refused, type Said, Select } from '@/design-system/kit';
import { viewWords } from '@/viewport/pictureView';
import { cn } from 'cn';
import { useWorkspace } from '@/workspace/context';
import { onReportLook, reportLook, setReportLook } from '@/workspace/reportSheet';
import { alike, Box, partOf, rowsFor } from './blendKit';
import { added, BY_PIT, byWords, cellName, changed, copied, freeName, gridOf, holds, letters, listed, moved, REPORT_COLUMNS, rowsSaid, runsOn, SECTION_WORDS, ticked, written, yearWords } from './reportRows';
import { PICTURES, type PitNow, reportPictures } from './reportPictures';
import type { BlendHeld } from './ScheduleBlend';
import { RibbonButton, RibbonGroup, RibbonRow } from './TableRibbon';

/** The rows of each sheet a workbook's preview shows. */
const ROWS = 60;
const SHOWN = ['page', 'workbook'] as const;
const words = (e: unknown) => (e instanceof Error ? e.message : String(e));

export interface ReportRun {
  ran: boolean;
  running: boolean;
  run: () => Promise<void>;
}

// ---- What it reads ----------------------------------------------------------------------------------------------------

/** The scenario's reports, read again as the project changes: the last ones stay on show meanwhile. */
function useReports(view: ScheduleSetupView): { of: string; list: ReportsListed | null; error: string | null } {
  const [held, setHeld] = useState<{ of: string; list: ReportsListed | null; error: string | null }>({ of: '', list: null, error: null });
  useEffect(() => {
    let live = true;
    scheduleReportList(view.id)
      .then((list) => live && setHeld({ of: view.id, list, error: null }))
      .catch((e) => live && setHeld({ of: view.id, list: null, error: words(e) }));
    return () => {
      live = false;
    };
  }, [view.id, view.generation, view.logged]);
  return held.of === view.id ? held : { of: view.id, list: null, error: null };
}

interface Shown {
  /** The report it's of, and the reading of the list it was asked for with. */
  of: string;
  list: ReportsListed | null;
  page: ReportPreview<string> | null;
  book: ReportPreview<BookSheet[]> | null;
  /** The pit pictures it was made with. */
  pictures: ReportPictures | null;
  error: string | null;
}
const NOTHING: Shown = { of: '', list: null, page: null, book: null, pictures: null, error: null };

/** The report as it would be made now, asked for once its list is read; what was shown stays until it comes. */
function usePreview(view: ScheduleSetupView, list: ReportsListed | null, report: ReportListed | null, workbook: boolean, ran: boolean, pit: PitNow): Shown & { waiting: boolean } {
  const [held, setHeld] = useState<Shown>(NOTHING);
  const name = report?.name ?? null;
  const of = `${view.id} ${workbook ? 'workbook' : 'page'} ${name}`;
  // What its pictures are of, by what it says: every edit brings a new summary, most with the same in it.
  const pictured = report?.sections.includes(PICTURES) ? JSON.stringify([pit.summary?.display, pit.summary?.layers, pit.sectionOpen]) : '';
  useEffect(() => {
    if (!list || !report || !ran) return;
    let live = true;
    const show = (more: Partial<Shown>) => live && setHeld({ ...NOTHING, of, list, ...more });
    void reportPictures(view.id, report, pit)
      .then((pictures) => (!live ? undefined : workbook ? scheduleReportSheets(view.id, report.name, ROWS, pictures).then((book) => show({ book, pictures })) : scheduleReportPage(view.id, report.name, pictures).then((page) => show({ page, pictures }))))
      .catch((e) => show({ error: words(e) }));
    return () => {
      live = false;
    };
  }, [list, of, ran, pictured, pictured ? pit.played : null]);
  return { ...(held.of === of ? held : NOTHING), waiting: held.of !== of || held.list !== list };
}

/** The files made of a report, newest first; none while the project isn't saved. */
function useFiles(view: ScheduleSetupView, name: string | null, saved: boolean): [ReportFile[], () => Promise<void>] {
  const [held, setHeld] = useState<{ of: string; files: ReportFile[] }>({ of: '', files: [] });
  const of = saved && name !== null ? `${view.id} ${view.name} ${name}` : '';
  const now = useRef(of);
  now.current = of;
  const read = async () => {
    if (!of || name === null) return;
    const files = await scheduleReportFiles(view.id, name).catch(() => []);
    if (now.current === of) setHeld({ of, files });
  };
  useEffect(() => void read(), [of]);
  return [held.of === of ? held.files : [], read];
}

// ---- The sheet --------------------------------------------------------------------------------------------------------

export function ReportSheet({ view, held, run, say, ribbonSlot }: { view: ScheduleSetupView; held: BlendHeld; run: ReportRun; say: (said: Said) => void; ribbonSlot: HTMLElement | null }) {
  const { summary, played, viewportNow, viewSettled, sectionOpen, colouring } = useWorkspace();
  const pit: PitNow = { viewport: viewportNow(), played, summary, sectionOpen, settled: viewSettled, names: colouring.names, pictureLook: colouring.pictureLook };
  const look = useSyncExternalStore(onReportLook, reportLook);
  const { list, error } = useReports(view);
  const reports = list?.reports ?? [];
  const report = reports.find((r) => alike(r.name, look.pick)) ?? reports[0] ?? null;
  const looks = summary?.display.colours?.looks?.map((l) => l.name) ?? [];
  const saved = !!summary?.path;
  const preview = usePreview(view, list, report, look.shown === 'workbook', run.ran, pit);
  const said = preview.page ?? preview.book;
  const [files, readFiles] = useFiles(view, report?.name ?? null, saved);
  const [making, setMaking] = useState(false);

  /** The reports written as `next` makes them of what's there when its turn comes, their table made first where there's none. */
  const change = (next: (now: ReportsListed) => ReportListed[], what: string, was: { from: string; to: string } | null = null) =>
    held.asOne(async (go) => {
      const now = await scheduleReportList(view.id);
      if (!partOf(await scheduleSetup(view.id), 'reports')) await go('schedule.make_part', { schedule: view.id, part: 'reports' });
      const t = partOf(await scheduleSetup(view.id), 'reports');
      if (!t) throw new Error('No Reports table was made');
      await go('table.set_rows', rowsFor(t, REPORT_COLUMNS, (rows) => written(rows, next(now), was)));
      return what;
    });
  /** The picked report changed, read afresh so two quick changes both hold. */
  const edit = (to: (r: ReportListed, now: ReportsListed) => Partial<ReportListed>, what: string) =>
    report && void change((now) => now.reports.flatMap((r) => (alike(r.name, report.name) ? changed([r], r.name, to(r, now)) : [r])), what);
  /** A report made, then picked: the one the list hasn't yet. */
  const make = (next: (now: ReportsListed) => ReportListed[], what: string) => {
    let name = '';
    void change((now) => {
      const then = next(now);
      name = then.find((r) => !now.reports.some((x) => x.name === r.name))?.name ?? '';
      return then;
    }, what).then((made) => made && setReportLook({ pick: name }));
  };
  const rename = (to: string) => {
    if (!report || !to.trim()) return;
    const name = freeName(to.trim(), reports.filter((r) => r !== report).map((r) => r.name));
    void change((now) => changed(now.reports, report.name, { name }), `${report.name} is ${name} now`, { from: report.name, to: name }).then((made) => made && setReportLook({ pick: name }));
  };
  const makeFiles = async (page: boolean, workbook: boolean) => {
    if (!report) return;
    setMaking(true);
    try {
      const made = await makeScheduleReport(view.id, report.name, { page, workbook }, await reportPictures(view.id, report, pit));
      say(ok(`Made beside the project and opened: ${made.map((f) => f.path.split(/[\\/]/).pop()).join(' and ')}`));
    } catch (e) {
      say(refused(words(e)));
    }
    await readFiles();
    setMaking(false);
  };

  const cantMake = !run.ran ? 'Run it first: a report is made from its run' : !saved ? 'Save the project first: a report goes in a folder beside it' : null;
  const ribbon = ribbonSlot && report && list && (
    <>
      <RibbonGroup name="Reports" slot="report-reports-group">
        <RibbonRow>
          <RibbonButton icon={<Plus />} onClick={() => make((now) => added(now.reports, report, now.sections[0]), 'A new report, with its summary alone')} title="A report with its summary alone: tick what else goes in" slot="report-new">
            New
          </RibbonButton>
          <RibbonButton icon={<Copy />} onClick={() => make((now) => copied(now.reports, report.name), `${report.name} copied`)} title={`A copy of ${report.name}, to change`} slot="report-copy">
            Copy
          </RibbonButton>
          <RibbonButton icon={<Trash2 />} disabled={reports.length < 2} onClick={() => void change((now) => now.reports.filter((r) => !alike(r.name, report.name)), `${report.name} taken out`)} title={reports.length < 2 ? 'A scenario always has one report' : `Takes ${report.name} out (one undo). The files made of it stay`} slot="report-remove">
            Remove
          </RibbonButton>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Make" slot="report-make-group">
        <RibbonRow>
          {(
            [
              ['Page', <FileText key="p" />, true, false, 'One page that opens in the browser, works offline and prints on A3 or A4 landscape'],
              ['Excel', <FileSpreadsheet key="x" />, false, true, 'An Excel workbook: its totals and ratios live formulas, its charts Excel’s own, every task a row'],
              ['Both', <Files key="b" />, true, true, 'The page and the workbook'],
            ] as const
          ).map(([name, icon, page, workbook, tip]) => (
            <RibbonButton key={name} icon={icon} primary disabled={cantMake !== null || making || !!preview.error} onClick={() => void makeFiles(page, workbook)} title={cantMake ?? `${tip}. In the project's reports folder, never over another`} slot={`report-make-${name.toLowerCase()}`}>
              {name}
            </RibbonButton>
          ))}
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Preview" slot="report-preview-group">
        <RibbonRow>
          <span className="self-center" data-slot="report-shown" data-on={look.shown}>
            <Choice value={look.shown} options={SHOWN} labels={{ page: 'Page', workbook: 'Workbook' }} onChange={(shown) => setReportLook({ shown })} label="As the page it makes, or the workbook" />
          </span>
        </RibbonRow>
      </RibbonGroup>
      <RibbonGroup name="Periods" slot="report-periods-group">
        <div className="flex flex-col gap-1">
          <Select className="h-6 w-44" aria-label="What the report is by" value={report.by} onChange={(e) => { const by = e.target.value; edit(() => ({ by }), `${report.name} is by ${by}`); }} data-slot="report-by">
            {list.by.map((b) => (
              <option key={b} value={b}>
                {byWords(b)}
              </option>
            ))}
          </Select>
          <Select className="h-6 w-44" aria-label="The month its years start in" value={report.year_starts} onChange={(e) => { const year = e.target.value; edit(() => ({ year_starts: year }), `${report.name}'s years start in ${year}`); }} data-slot="report-year">
            {list.years.map((y) => (
              <option key={y} value={y}>
                {yearWords(y)}
              </option>
            ))}
          </Select>
        </div>
      </RibbonGroup>
      {report.sections.includes(PICTURES) && (
        <RibbonGroup name="Pit pictures" slot="report-pictures-group">
          <RibbonRow>
            <RibbonButton icon={<Camera />} disabled={!pit.viewport || !played} onClick={() => { const from = viewportNow()?.pictureView(); if (from) edit(() => ({ view: viewWords(from) }), `${report.name}'s pictures are taken from the view on Play`); }} title="Takes its pictures from where the view on Play is now: turn, pan and zoom it there first" slot="report-use-view">
              Use Play's view
            </RibbonButton>
            <RibbonButton icon={<Maximize />} disabled={!report.view} onClick={() => edit(() => ({ view: '' }), `${report.name}'s pictures have the whole pit in`)} title={report.view ? `The whole pit again, in place of ${report.view}` : 'Its pictures have the whole pit in already'} slot="report-whole-pit">
              Whole pit
            </RibbonButton>
          </RibbonRow>
          <Select
            className="h-6 w-44"
            aria-label="What its pictures are coloured by"
            title={looks.length > 0 ? 'The diggers at work, or the solids as a saved look has them, with its legends beside the pictures' : 'The diggers at work. Save a look with Colour by, over the view, to have the pictures in it'}
            value={report.look}
            onChange={(e) => {
              const to = e.target.value;
              edit(() => ({ look: to }), to ? `${report.name}'s pictures are in the look ${to}` : `${report.name}'s pictures show the diggers at work`);
            }}
            data-slot="report-look"
          >
            <option value="">Diggers at work</option>
            {(report.look && !looks.some((l) => alike(l, report.look)) ? [...looks, report.look] : looks).map((l) => (
              <option key={l} value={alike(l, report.look) ? report.look : l}>
                {l}
              </option>
            ))}
          </Select>
        </RibbonGroup>
      )}
    </>
  );

  if (error)
    return (
      <p className="p-3 text-destructive" data-slot="report-error">
        {error}. Put it right in {view.parts.find((p) => p.part === 'reports')?.name ?? 'its reports table'}, on the Tables side, or undo.
      </p>
    );
  if (!list || !report) return <p className="p-3 text-muted-foreground">Reading its reports…</p>;
  return (
    <div className="flex min-h-0 min-w-0 flex-1" data-slot="report-sheet" data-report={report.name} data-reports={reports.length} data-own={list.own ? 'yes' : 'no'} data-shown={look.shown} data-waiting={preview.waiting && run.ran ? 'yes' : 'no'} data-making={making ? 'yes' : 'no'}>
      {ribbonSlot && createPortal(ribbon, ribbonSlot)}
      <aside className="flex w-64 shrink-0 flex-col gap-3 overflow-auto border-r border-border p-3" aria-label="Reports, and what goes in this one">
        <section className="flex flex-col gap-0.5" data-slot="report-list">
          <h3 className="px-2 pb-1 font-semibold text-muted-foreground">Reports of {view.name}</h3>
          {reports.map((r) => (
            <button key={r.name} type="button" className={cn('flex w-full items-baseline justify-between gap-2 rounded px-2 py-1 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring', r === report && 'bg-selection')} aria-pressed={r === report} onClick={() => setReportLook({ pick: r.name, sheet: '', cell: { row: 1, column: 0 } })} data-slot="report-row" data-name={r.name}>
              <span className="truncate font-medium">{r.name}</span>
              <span className="shrink-0 text-muted-foreground">
                {r.sections.length} section{r.sections.length === 1 ? '' : 's'}
              </span>
            </button>
          ))}
        </section>
        <section className="flex flex-col gap-1">
          <h3 className="px-2 font-semibold text-muted-foreground">Its name</h3>
          <div className="px-1" data-slot="report-name">
            <Box value={report.name} label="The report's name, as its files have it" numeric={false} onCommit={rename} />
          </div>
        </section>
        <Sections report={report} all={list.sections} byPit={list.by_pit} workbook={look.shown === 'workbook'} left={said?.left_out ?? []} onTick={(s, on) => edit((r, now) => ({ sections: ticked(r.sections, now.sections, s, on) }), `${s} ${on ? 'goes in' : 'left out of'} ${report.name}`)} onMove={(s, by) => edit((r) => ({ sections: moved(r.sections, s, by) }), `${s} moved ${by < 0 ? 'up' : 'down'}`)} />
        <Made files={files} saved={saved} say={say} />
      </aside>
      <div className="flex min-w-0 flex-1 flex-col">
        {!run.ran ? (
          <div className="flex flex-wrap items-center gap-3 p-3" data-slot="report-not-run">
            <span>{view.name} hasn't been run, so there's nothing to report yet.</span>
            <PanelButton variant="default" disabled={!view.ready || run.running} onClick={() => void run.run()} title={view.ready ? undefined : 'Fix the check first'}>
              <Play className="size-3" /> {run.running ? 'Running…' : 'Run it'}
            </PanelButton>
          </div>
        ) : preview.error ? (
          <p className="p-3 text-destructive" data-slot="report-preview-error">
            {preview.error}
          </p>
        ) : said ? (
          <>
            {said.changed.length > 0 && <OldRun said={said.changed} view={view} run={run} />}
            {preview.page && <PagePreview html={preview.page.made} name={report.name} of={`${view.id} ${report.name}`} />}
            {preview.book && <BookPreview sheets={preview.book.made} look={look} pictures={preview.pictures} />}
          </>
        ) : (
          <p className="p-3 text-muted-foreground">Making its {look.shown}…</p>
        )}
      </div>
    </div>
  );
}

/** What goes in, in order: each ticked or not, and moved past the next one that is. */
function Sections({ report, all, byPit, workbook, left, onTick, onMove }: { report: ReportListed; all: string[]; byPit: string; workbook: boolean; left: ReportPreview<unknown>['left_out']; onTick: (section: string, on: boolean) => void; onMove: (section: string, by: -1 | 1) => void }) {
  return (
    <section className="flex flex-col gap-0.5" data-slot="report-sections" data-in={report.sections.join()}>
      <h3 className="px-2 pb-1 font-semibold text-muted-foreground">What goes in, in this order</h3>
      {workbook && <p className="px-2 pb-1 text-muted-foreground">The order is the page's. A workbook's sheets always come in their own, so another workbook can link to them.</p>}
      {listed(report.sections, all).map(({ section, on }) => {
        const why = on ? left.find((l) => l.section === section)?.why : undefined;
        const at = report.sections.indexOf(section);
        const headed = section === BY_PIT ? byPit : section;
        return (
          <div key={section} className="group flex items-start gap-1 rounded px-2 py-1 hover:bg-accent/60" data-slot="report-section" data-section={section} data-on={on ? 'yes' : 'no'} data-left={why ?? ''}>
            <Check className="min-w-0 flex-1 items-start" checked={on} onChange={(next) => onTick(section, next)} label={headed} slot="report-tick">
              <span className="min-w-0">
                <span className={cn('block font-medium', !on && 'text-muted-foreground')}>{headed}</span>
                <span className={cn('block', why ? 'text-warning' : 'text-muted-foreground')}>{why ? `Left out: ${why}` : SECTION_WORDS[section]}</span>
              </span>
            </Check>
            {on && (
              <span className="flex shrink-0">
                {([-1, 1] as const).map((by) => (
                  <PanelButton key={by} row variant="ghost" className="w-6 px-0" disabled={by < 0 ? at === 0 : at === report.sections.length - 1} onClick={() => onMove(section, by)} aria-label={`${section} ${by < 0 ? 'up' : 'down'}`} title={by < 0 ? 'Up' : 'Down'} data-slot={by < 0 ? 'report-up' : 'report-down'}>
                    {by < 0 ? <ArrowUp className="size-3" /> : <ArrowDown className="size-3" />}
                  </PanelButton>
                ))}
              </span>
            )}
          </div>
        );
      })}
    </section>
  );
}

/** The files made of it, newest first, each opened by a click. */
function Made({ files, saved, say }: { files: ReportFile[]; saved: boolean; say: (said: Said) => void }) {
  return (
    <section className="flex flex-col gap-0.5" data-slot="report-files" data-files={files.length}>
      <h3 className="px-2 pb-1 font-semibold text-muted-foreground">Made</h3>
      {files.length === 0 && <p className="px-2 text-muted-foreground">{saved ? 'None yet: Page, Excel or Both makes it.' : 'Save the project to make one: it goes in a folder beside it.'}</p>}
      {files.map((f) => {
        const book = f.path.toLowerCase().endsWith('.xlsx');
        return (
          <button key={f.path} type="button" className="flex w-full items-center gap-1.5 rounded px-2 py-1 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring" title={`Open ${f.path}`} onClick={() => void openReport(f.path).catch((e) => say(refused(words(e))))} data-slot="report-file" data-path={f.path}>
            {book ? <FileSpreadsheet className="size-3.5 shrink-0" /> : <FileText className="size-3.5 shrink-0" />}
            <span className="truncate">{new Date(f.modified_unix_ms).toLocaleString('en-AU', { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit', hour12: false })}</span>
            <span className="ml-auto text-muted-foreground">{book ? 'Excel' : 'Page'}</span>
          </button>
        );
      })}
    </section>
  );
}

function OldRun({ said, view, run }: { said: string[]; view: ScheduleSetupView; run: ReportRun }) {
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-3 bg-warning/15 px-3 py-2 text-warning" role="status" data-slot="report-old">
      <span className="min-w-60 flex-1">
        <b>From a run older than its setup.</b> {said.join('; ')}.
      </span>
      <PanelButton disabled={!view.ready || run.running} onClick={() => void run.run()} title={view.ready ? 'Runs it again, so the report has what its setup says now' : 'Fix the check first'} data-slot="report-run-again">
        {run.running ? 'Running…' : 'Run it again'}
      </PanelButton>
    </div>
  );
}

// ---- The previews -----------------------------------------------------------------------------------------------------

/** The page in a frame of its own, as its file has it, kept where it was scrolled to as the report changes. It has no script. */
function PagePreview({ html, name, of }: { html: string; name: string; of: string }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const at = useRef({ of, y: 0 });
  if (at.current.of !== of) at.current = { of, y: 0 };
  const loaded = () => {
    const page = frame.current?.contentWindow;
    if (!page) return;
    page.scrollTo(0, at.current.y);
    page.addEventListener('scroll', () => (at.current.y = page.scrollY));
  };
  return <iframe ref={frame} className="min-h-0 w-full flex-1 border-0 bg-white" title={`${name}, as its page`} sandbox="allow-same-origin" srcDoc={html} onLoad={loaded} data-slot="report-page" />;
}

const LOOKS: Record<BookCell['look'], string> = {
  title: 'text-base font-bold',
  quiet: 'text-[#5d6570]',
  warn: 'font-semibold text-[#8a5200]',
  head: 'border-b-[#a9adb8] font-semibold',
  group: 'bg-[#eef0f4] font-semibold',
  bar: 'bg-[#bdd8f7]',
  bold: 'font-semibold',
  text: '',
};

/** The workbook as Excel opens it: a cell picked shows its formula, and the sheets are along the foot. Paper, whatever the look. */
function BookPreview({ sheets, look, pictures }: { sheets: BookSheet[]; look: ReturnType<typeof reportLook>; pictures: ReportPictures | null }) {
  const sheet = sheets.find((s) => s.name === look.sheet) ?? sheets[0];
  const grid = gridOf(sheet);
  const { row, column } = look.cell;
  const cell = grid.rows[row - 1]?.[column];
  const box = useRef<HTMLDivElement>(null);
  const pick = (r: number, c: number) => setReportLook({ cell: { row: Math.min(Math.max(r, 1), grid.rows.length), column: Math.min(Math.max(c, 0), grid.columns - 1) } });
  const key = (e: KeyboardEvent) => {
    const by = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[e.key];
    if (!by) return;
    e.preventDefault();
    pick(row + by[0], column + by[1]);
  };
  // Newer web views give a promise back from a scroll, which an effect mustn't return.
  useEffect(() => void box.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' }), [row, column]);
  useEffect(() => void box.current?.scrollTo(0, 0), [sheet.name]);
  const said = rowsSaid(sheet, ROWS);
  const px = (w: number | undefined) => (w ?? 9) * 7 + 5;
  return (
    <div className="flex min-h-0 flex-1 flex-col bg-white text-[#1b1f24]" data-slot="report-book" data-sheet={sheet.name} data-sheets={sheets.map((s) => s.name).join()} data-rows={sheet.rows} data-cell={cellName(row, column)}>
      <div className="flex shrink-0 items-center gap-2 border-b border-[#d5d9df] px-2 py-1">
        <b className="w-12 text-center">{cellName(row, column)}</b>
        <i className="text-[#5d6570]">fx</i>
        <code className="min-w-0 flex-1 truncate" title={holds(cell)} data-slot="report-formula">
          {holds(cell)}
        </code>
      </div>
      <div ref={box} className="min-h-0 flex-1 overflow-auto outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset" tabIndex={0} onKeyDown={key} aria-label={`The ${sheet.name} sheet: arrow keys go from cell to cell`}>
        <table className="table-fixed border-separate border-spacing-0 text-xs" style={{ width: 40 + Array.from({ length: grid.columns }, (_, c) => px(sheet.widths[c])).reduce((a, b) => a + b, 0) }} role="grid">
          <colgroup>
            <col style={{ width: 40 }} />
            {Array.from({ length: grid.columns }, (_, c) => (
              <col key={c} style={{ width: px(sheet.widths[c]) }} />
            ))}
          </colgroup>
          <thead>
            <tr>
              <th className="sticky top-0 left-0 z-20 border-r border-b border-[#d5d9df] bg-[#f3f4f6]" />
              {Array.from({ length: grid.columns }, (_, c) => (
                <th key={c} className={cn('sticky top-0 z-10 border-r border-b border-[#d5d9df] bg-[#f3f4f6] font-normal text-[#5d6570]', c === column && 'bg-[#dfe5ee]')}>
                  {letters(c)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {grid.rows.map((cells, r) => (
              <tr key={r} className="h-5">
                <th className={cn('sticky left-0 z-10 border-r border-b border-[#d5d9df] bg-[#f3f4f6] font-normal text-[#5d6570]', r + 1 === row && 'bg-[#dfe5ee]')}>{r + 1}</th>
                {cells.map((c, k) => {
                  const on = r + 1 === row && k === column;
                  const picture = sheet.pictures.find((p) => p.row === r + 1 && p.column === k);
                  return (
                    <td key={k} className={cn('cursor-cell border-b border-transparent px-1 whitespace-nowrap', c && LOOKS[c.look], c?.right && 'text-right tabular-nums', picture ? 'relative' : !runsOn(cells, k) && 'overflow-hidden', on && 'outline-2 -outline-offset-1 outline-[#1f6f43]')} role="gridcell" aria-selected={on} style={c?.fill ? { background: c.fill } : undefined} onClick={() => pick(r + 1, k)} data-slot={c ? 'report-cell' : undefined} data-at={c ? cellName(r + 1, k) : undefined}>
                      {c?.shown}
                      {picture && <img className="absolute top-0 left-0 z-[5] max-w-none border border-[#d5d9df]" style={{ width: picture.wide }} src={`data:image/jpeg;base64,${pictures?.each[picture.which]?.file ?? ''}`} alt="" data-slot="report-book-picture" />}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
        {sheet.charts.length > 0 && (
          <div className="sticky left-0 flex w-fit flex-wrap gap-3 p-3" data-slot="report-charts" data-charts={sheet.charts.join('; ')}>
            {sheet.charts.map((c) => (
              <div key={c} className="flex h-28 w-64 flex-col justify-between rounded border border-[#d5d9df] p-3">
                <b>{c}</b>
                <span className="text-[#5d6570]">Excel draws this one, by month. The page has it too.</span>
              </div>
            ))}
          </div>
        )}
      </div>
      {said && (
        <p className="shrink-0 border-t border-[#d5d9df] px-3 py-1 text-[#5d6570]" data-slot="report-rows-said">
          {said}
        </p>
      )}
      <div className="flex shrink-0 overflow-x-auto border-t border-[#d5d9df] bg-[#f3f4f6]" role="tablist" aria-label="The workbook's sheets">
        {sheets.map((s) => (
          <button key={s.name} type="button" role="tab" aria-selected={s === sheet} className={cn('shrink-0 border-r border-[#d5d9df] px-3 py-1 outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset', s === sheet ? 'bg-white font-semibold text-[#1f6f43]' : 'text-[#3c434b] hover:bg-white')} onClick={() => setReportLook({ sheet: s.name, cell: { row: 1, column: 0 } })} data-slot="report-tab" data-name={s.name}>
            {s.name}
          </button>
        ))}
      </div>
    </div>
  );
}
