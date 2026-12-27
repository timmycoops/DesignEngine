import { useEffect, useMemo, useState } from 'react';
import { objectDetails, type RunStep } from '../bridge';
import { ok, PanelButton, refused, type Said, Select, TextInput } from '@/design-system/kit';
import { useWorkspace } from '@/workspace/context';
import { cutsFrom, NO_RAW_ASH, rawAshOf, washMissing, type WashRow, washRows } from './washGuess';

/** The cuts a laboratory usually floats at (Tim, 27 December: "Floats 1.3-1.8 is standard"). */
const USUAL_CUTS = '1.30 1.40 1.50 1.60 1.70 1.80';

/**
 * + Washability (0135): a yield and an ash grid a cut, cumulative floats, and the raw ash, picked from the seam model the
 * table's Interrogate step reads. Adding it carries them through the reserves dataflow and puts a formula after it that
 * makes each record's fractions, in the table's fraction set; Run fills them in.
 */
export function WashabilityForm({ table, steps, onDone }: { table: { id: string; name: string }; steps: RunStep[]; onDone: (said: Said) => void }) {
  const { addWashability } = useWorkspace();
  const interrogate = steps.find((s) => s.kind === 'interrogate');
  const model = interrogate?.kind === 'interrogate' ? interrogate.model : null;
  const [codes, setCodes] = useState<string[] | null>(null);
  const [cutText, setCutText] = useState(USUAL_CUTS);
  const [picked, setPicked] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    if (model)
      void objectDetails(model).then((d) => {
        if (!live || d.measures.kind !== 'seam_model') return;
        const m = d.measures.model;
        setCodes([...new Set(m.horizons.flatMap((h) => Object.keys(h.grids)))].filter((c) => c !== m.density).sort((a, b) => a.localeCompare(b, undefined, { numeric: true })));
      });
    return () => {
      live = false;
    };
  }, [model]);
  const cuts = useMemo(() => cutsFrom(cutText), [cutText]);
  const rows: WashRow[] = useMemo(
    () => washRows(cuts ?? [], codes ?? []).map((r) => ({ ...r, yield: picked[`y${r.density}`] ?? r.yield, ash: picked[`a${r.density}`] ?? r.ash })),
    [cuts, codes, picked],
  );
  const raw = picked.raw ?? rawAshOf(codes ?? []);
  const missing = !cuts ? 'the cuts are densities, lightest first: 1.30 1.40 1.50' : washMissing(rows, raw);
  const add = async () => {
    setBusy(true);
    const reply = await addWashability(table.id, { cuts: rows, raw_ash: raw === NO_RAW_ASH ? '' : raw });
    setBusy(false);
    onDone(reply.error ? refused(reply.error) : ok(`Washability added at ${rows.length} cuts: Run fills it in. Its formula is the last row dataflow step.`));
  };
  const grid = (key: string, label: string, value: string, none?: string) => (
    <Select className="h-7 w-36" aria-label={label} value={value} onChange={(e) => setPicked((p) => ({ ...p, [key]: e.target.value }))}>
      <option value="">pick a grid</option>
      {none && <option value={NO_RAW_ASH}>{none}</option>}
      {(codes ?? []).map((c) => (
        <option key={c} value={c}>
          {c}
        </option>
      ))}
    </Select>
  );
  if (!model)
    return (
      <div className="mb-2 rounded border border-border p-2 text-muted-foreground" data-slot="build-washability-form">
        Add an Interrogate step first: it says which seam model the yield and ash grids are in.
      </div>
    );
  return (
    <div className="mb-2 flex flex-col gap-2 rounded border border-border p-2" data-slot="build-washability-form" data-grids={codes?.length ?? ''}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="w-24 text-muted-foreground">Floats at</span>
        <TextInput className="h-7 w-64" label="The cut points, lightest first" value={cutText} onChange={setCutText} />
        <span className="text-muted-foreground">Yield and ash are of everything that floats at each cut, in % or from 0 to 1.</span>
      </div>
      <table className="w-fit">
        <thead>
          <tr className="text-left text-muted-foreground">
            <th className="w-24 font-normal">Cut</th>
            <th className="pr-2 font-normal">Yield grid</th>
            <th className="font-normal">Ash grid</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.density} data-slot="washability-cut">
              <td className="tabular-nums">F{r.density.toFixed(2)}</td>
              <td className="py-0.5 pr-2">{grid(`y${r.density}`, `F${r.density.toFixed(2)} yield grid`, r.yield)}</td>
              <td className="py-0.5">{grid(`a${r.density}`, `F${r.density.toFixed(2)} ash grid`, r.ash)}</td>
            </tr>
          ))}
          <tr>
            <td>Raw coal</td>
            <td className="text-muted-foreground">100</td>
            <td className="py-0.5">{grid('raw', 'Raw ash grid', raw, rows.length ? `no grid: F${rows[rows.length - 1].density.toFixed(2)}'s` : undefined)}</td>
          </tr>
        </tbody>
      </table>
      <div className="flex flex-wrap items-center gap-2">
        <PanelButton row variant="default" disabled={!!missing || busy || !codes} onClick={() => void add()} data-slot="build-washability-add">
          Add washability
        </PanelButton>
        <span className="text-muted-foreground" data-slot="build-washability-missing">
          {codes ? missing || 'Where a grid gives each fraction by itself, one line of its formula changes.' : "Reading the seam model's grids…"}
        </span>
      </div>
    </div>
  );
}
