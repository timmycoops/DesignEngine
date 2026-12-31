import { FilePlus2, FolderOpen, FolderClock, X } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import { type ProjectThere, projectThere } from '@/bridge';
import { Card, PageHead, TextButton } from '@/design-system/kit';
import { cn } from 'cn';
import { forgetProject, openedWords, placeOf, recents, sizeWords } from './recents';

/** Each project's file looked for where it was: `undefined` while it's being looked for, null when it isn't there. */
function useThere(paths: readonly string[]): Record<string, ProjectThere | null | undefined> {
  const [there, setThere] = useState<Record<string, ProjectThere | null>>({});
  const key = paths.join('\n');
  useEffect(() => {
    let live = true;
    // One at a time each: a drive that's gone doesn't hold the rest up.
    for (const path of paths) if (!(path in there)) void projectThere(path).catch(() => null).then((t) => live && setThere((was) => ({ ...was, [path]: t })));
    return () => {
      live = false;
    };
  }, [key]);
  return there;
}

function Way({ icon, title, line, onClick, disabled, slot }: { icon: ReactNode; title: string; line: string; onClick: () => void; disabled: boolean; slot: string }) {
  return (
    <button
      type="button"
      className="flex items-start gap-3 rounded-md px-3 py-2 text-left hover:bg-accent disabled:opacity-50 [&_svg]:mt-0.5 [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:text-primary"
      onClick={onClick}
      disabled={disabled}
      data-slot={slot}
    >
      {icon}
      <span>
        <span className="block text-sm font-semibold">{title}</span>
        <span className="block text-muted-foreground">{line}</span>
      </span>
    </button>
  );
}

/**
 * The start page (decision 0147), over the whole window but its foot when the app opens with no project: the projects
 * opened on this machine, the last one ready for Enter, and the ways to start another. Gone once a project is open or a
 * new one is started. `opening` is the path being opened; `problem` why the last one wasn't.
 */
export function StartPage({ opening, problem, onOpen, onBrowse, onFolder, onNew }: { opening: string | null; problem: string | null; onOpen: (path: string) => void; onBrowse: () => void; onFolder: () => void; onNew: () => void }) {
  const [list, setList] = useState(() => recents());
  const there = useThere(list.map((r) => r.path));
  // One from before the list was kept, and gone since, isn't worth a row.
  const shown = list.filter((r) => r.opened !== null || there[r.path] !== null);
  const busy = opening !== null;
  const first = shown.find((r) => there[r.path] !== null)?.path;
  return (
    <div className="absolute inset-0 z-30 overflow-auto bg-background text-xs" data-slot="start-page" data-count={shown.length}>
      <div className="mx-auto flex min-h-full max-w-5xl flex-col gap-6 px-8 pt-[12vh] pb-8">
        <PageHead title="Zovlyn Pit Design" line="Pit design, coal reserves and scheduling" />
        <div className="grid grid-cols-[15rem_1fr] items-start gap-8">
          <div className="-ml-3 flex flex-col gap-1">
            <Way icon={<FilePlus2 />} title="New project" line="Empty: import surfaces, strings or solids into it" onClick={onNew} disabled={busy} slot="start-new" />
            <Way icon={<FolderOpen />} title="Open a project…" line="A .zdp file" onClick={onBrowse} disabled={busy} slot="start-open" />
            <Way icon={<FolderClock />} title="Open an older folder…" line="A .zdproj folder, saved as a .zdp beside it" onClick={onFolder} disabled={busy} slot="start-folder" />
          </div>
          <Card title="Recent projects" small={shown.length > 0 ? 'on this machine, the last one first' : undefined} slot="start-recent" flush>
            {shown.length === 0 && <p className="p-3 text-muted-foreground">None opened on this machine yet. Each one you open or save is listed here.</p>}
            {shown.map((r) => {
              const { name, folder } = placeOf(r.path);
              const gone = there[r.path] === null;
              return (
                <div key={r.path} className="group flex items-center border-b border-border/60 last:border-b-0 hover:bg-accent" data-slot="start-recent-row" data-path={r.path} data-gone={gone ? 'yes' : 'no'}>
                  <button
                    type="button"
                    autoFocus={r.path === first}
                    className="grid min-w-0 flex-1 grid-cols-[1fr_8rem_5rem] items-center gap-3 px-3 py-2 text-left outline-none focus-visible:bg-selection disabled:opacity-60"
                    disabled={busy || gone}
                    title={gone ? `${r.path} isn't there now: it was moved, renamed or deleted, or its drive isn't connected` : r.path}
                    onClick={() => onOpen(r.path)}
                  >
                    <span className="min-w-0">
                      <span className={cn('block truncate text-sm font-semibold', gone && 'text-muted-foreground')}>{name}</span>
                      <span className="block truncate text-muted-foreground">{folder}</span>
                    </span>
                    <span className="text-muted-foreground tabular-nums">{opening === r.path ? 'Opening…' : openedWords(r.opened)}</span>
                    <span className={cn('text-right tabular-nums', gone ? 'text-warning' : 'text-muted-foreground')}>{gone ? 'Not found' : there[r.path] ? sizeWords(there[r.path]!.bytes) : ''}</span>
                  </button>
                  <TextButton
                    className={cn('mr-2', !gone && 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100')}
                    title="Take it off this list; the project itself is left as it is"
                    aria-label={`Take ${name} off the list`}
                    onClick={() => {
                      forgetProject(r.path);
                      setList(recents());
                    }}
                  >
                    <X className="size-3.5" />
                  </TextButton>
                </div>
              );
            })}
          </Card>
        </div>
        {problem && (
          <p className="text-destructive" role="alert" data-slot="start-problem">
            {problem}
          </p>
        )}
      </div>
    </div>
  );
}
