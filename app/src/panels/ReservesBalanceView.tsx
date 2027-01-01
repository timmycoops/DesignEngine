import { useEffect, useState } from 'react';
import { type BreakdownField, type MovesUnder, type TableBalance, tableBalance, tableMoves } from '@/bridge';
import { BarRows, Card, StatusBadge } from '@/design-system/kit';
import { cn } from 'cn';
import { valueText } from './columnSteps';
import { balanceLead, balanceRows, coalMoved, hasBalance, mineChecks } from './reservesBalance';
import { Words } from './ScheduleTrucks';
import { endRows, groupWords } from './stepMoves';
import { wordsOf } from './truckSums';

/**
 * The Balance view of the Reserves table tab (decision 0086): the node's coal, waste and total a row a stage, Imported ›
 * Insitu › ROM › Scheduled, with what moved between them signed as it changes each part, and each stage's check, green
 * where it holds and red where it doesn't.
 */
export function ReservesBalance({ fields, node, table, path }: { fields: BreakdownField[]; node: string; table: string; path: string[] }) {
  const checks = mineChecks(fields);
  if (!hasBalance(fields)) {
    if (checks.length) return <MineChecks checks={checks} node={node} />;
    return (
      <div className="p-3 text-muted-foreground" data-slot="reserves-balance">
        This table was made before the balance: Run again, every block, in the Dataflow tab writes it in place.
      </div>
    );
  }
  const rows = balanceRows(fields);
  const lead = balanceLead(rows, node);
  const bars = coalMoved(rows);
  const moved = (x: number | null) => (x === null ? '' : `${x > 0 ? '+' : x < 0 ? '−' : ''}${valueText(Math.abs(x), 'm3')}`);
  return (
    <div className="flex flex-col gap-3 p-3" data-slot="reserves-balance">
      <p className="max-w-[82ch] text-base" data-slot="balance-opens" data-lead={wordsOf(lead)}>
        <Words said={lead} />
      </p>
      {bars.length > 0 && (
        <Card slot="balance-moved" title="What moved the coal" small="m³" className="max-w-3xl">
          <BarRows slot="balance-bar" rows={bars.map((b) => ({ ...b, value: b.by }))} />
        </Card>
      )}
      <Card slot="balance-stages" title="Stage by stage" small="m³, each stage checked against the one before" flush className="w-fit max-w-full">
        <table className="border-separate border-spacing-0 tabular-nums">
          <thead>
            <tr>
              <th className="border-b border-border px-2 py-1 text-left font-medium text-muted-foreground">stage</th>
              {['Coal', 'Waste', 'Total'].map((p) => (
                <th key={p} className="min-w-28 border-b border-border px-2 py-1 text-right font-medium">
                  {p}
                </th>
              ))}
              <th className="border-b border-border px-2 py-1" />
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr
                key={r.key}
                data-balance={r.key}
                data-kind={r.kind}
                data-holds={r.holds === undefined ? undefined : r.holds ? 'yes' : 'no'}
                className={cn(r.kind === 'stage' && 'font-semibold', r.kind === 'move' && 'text-muted-foreground', r.kind === 'check' && 'text-xs')}
              >
                <td className={cn('px-2 py-0.5', r.kind !== 'stage' && 'pl-6', r.kind === 'stage' && 'border-t border-border')}>{r.label}</td>
                {[r.coal, r.waste, r.total].map((x, i) => (
                  <td
                    key={i}
                    className={cn('px-2 py-0.5 text-right', r.kind === 'stage' && 'border-t border-border', r.kind === 'check' && (r.holds ? 'text-ok' : 'text-destructive'))}
                  >
                    {r.kind === 'move' ? moved(x) : valueText(r.kind === 'check' && r.holds && x !== null ? 0 : x, 'm3')}
                  </td>
                ))}
                <td className={cn('px-2 py-0.5', r.kind === 'stage' && 'border-t border-border')}>
                  {r.kind === 'check' &&
                    (r.holds ? (
                      <StatusBadge tone="ok" title="Coal, waste and the total each hold to within 1e-6 of the imported volume">
                        holds
                      </StatusBadge>
                    ) : (
                      <StatusBadge tone="refused" title="Volume isn't accounted for between these stages: open the block's column in the Dataflow tab to see where">
                        off
                      </StatusBadge>
                    ))}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Card>
      <WhereItEnded table={table} path={path} node={node} fields={fields} />
      {checks.length > 0 && <MineChecks checks={checks} node={node} />}
    </div>
  );
}

/**
 * The mine's own checks (decision 0101, workstream 3), written by `check()` and `required()` in a table script step:
 * each one's difference over the node and the leaves out or missing, holding where none is.
 */
function MineChecks({ checks, node }: { checks: ReturnType<typeof mineChecks>; node: string }) {
  return (
    <div data-slot="reserves-mine-checks">
      <div className="mb-1 text-muted-foreground">{node}: the mine's own checks, from its table script step.</div>
      <table className="border-separate border-spacing-0 tabular-nums">
        <thead>
          <tr>
            <th className="border-b border-border px-2 py-1 text-left font-medium text-muted-foreground">check</th>
            <th className="min-w-28 border-b border-border px-2 py-1 text-right font-medium">difference</th>
            <th className="min-w-28 border-b border-border px-2 py-1 text-right font-medium">leaves</th>
            <th className="border-b border-border px-2 py-1" />
          </tr>
        </thead>
        <tbody>
          {checks.map((c) => (
            <tr key={c.name} data-check={c.name} data-holds={c.holds ? 'yes' : 'no'}>
              <td className="px-2 py-0.5">{c.name}</td>
              <td className={cn('px-2 py-0.5 text-right', !c.holds && 'text-destructive')}>{c.kind === 'adds' ? valueText(c.difference, c.unit) : ''}</td>
              <td className={cn('px-2 py-0.5 text-right', !c.holds && 'text-destructive')}>
                {c.leaves === null ? '' : `${c.leaves} ${c.kind === 'adds' ? 'out' : 'missing'}`}
              </td>
              <td className="px-2 py-0.5">
                {c.holds ? (
                  <StatusBadge tone="ok" title={c.kind === 'adds' ? 'Every leaf adds up within the tolerance' : 'Every leaf asked has a value'}>
                    holds
                  </StatusBadge>
                ) : (
                  <StatusBadge tone="refused" title="The run's notes name each leaf out: Run again in the Dataflow tab shows them">
                    off
                  </StatusBadge>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** The moves listed one by one under a node at most; past it, only added up by step and destination. */
const LISTED = 200;

/**
 * Where the node's material ended (decision 0115, 5d), read from the table's moves, which come apart from its other
 * details: BCM by destination, their total against the blocks' in situ, the underburden apart; then the moves added up
 * by step and destination, and one by one where there are few enough.
 */
function WhereItEnded({ table, path, node, fields }: { table: string; path: string[]; node: string; fields: BreakdownField[] }) {
  const [read, setRead] = useState<{ balance: TableBalance; moves: MovesUnder } | null>(null);
  const [why, setWhy] = useState<string | null>(null);
  const key = JSON.stringify(path);
  useEffect(() => {
    let live = true;
    const at: string[] = JSON.parse(key);
    Promise.all([tableBalance(table, at), tableMoves(table, at, LISTED)])
      .then(([balance, moves]) => live && (setRead({ balance, moves }), setWhy(null)))
      .catch((e) => live && (setRead(null), setWhy(String(e))));
    return () => {
      live = false;
    };
    // Read again when the node changes or the table's figures do (a run writes both).
  }, [table, key, fields]);
  if (why) return <div className="text-destructive">{why}</div>;
  if (!read) return null;
  const { balance, moves } = read;
  if (balance.columns === 0) {
    return (
      <div className="text-muted-foreground" data-slot="reserves-ends">
        {node}: no block column's ends are kept on this table. A run since its Move steps (decision 0115) writes them.
      </div>
    );
  }
  const th = 'border-b border-border px-2 py-1 font-medium';
  return (
    <div data-slot="reserves-ends">
      <div className="mb-1 text-muted-foreground">
        {node}: where its material ended, BCM by destination over {balance.columns.toLocaleString('en-AU')} block column{balance.columns === 1 ? '' : 's'}, from their moves.
      </div>
      <table className="border-separate border-spacing-0 tabular-nums">
        <thead>
          <tr>
            <th className={cn(th, 'text-left text-muted-foreground')}>ended</th>
            <th className={cn(th, 'min-w-28 text-right')}>m³</th>
          </tr>
        </thead>
        <tbody>
          {endRows(balance.ends).map((r) => (
            <tr key={r.to} data-end={r.to} className={cn(r.underburden && 'text-muted-foreground')}>
              <td className="px-2 py-0.5">{r.to}</td>
              <td className="px-2 py-0.5 text-right">{valueText(r.bcm, 'm3')}</td>
            </tr>
          ))}
          <tr className="font-semibold" data-end="total">
            <td className="border-t border-border px-2 py-0.5">in situ, the blocks{balance.underburden ? ' (underburden apart)' : ''}</td>
            <td className="border-t border-border px-2 py-0.5 text-right">{valueText(balance.total, 'm3')}</td>
          </tr>
        </tbody>
      </table>
      {moves.count === 0 ? (
        <div className="mt-2 text-muted-foreground">No move under {node}: every step left its material where it lay.</div>
      ) : (
        <>
          <div className="mt-2 mb-1 text-muted-foreground">
            {moves.count.toLocaleString('en-AU')} move{moves.count === 1 ? '' : 's'}, by step and where they went:
          </div>
          <table className="border-separate border-spacing-0 tabular-nums" data-slot="reserves-move-groups">
            <thead>
              <tr>
                <th className={cn(th, 'text-left text-muted-foreground')}>step</th>
                <th className={cn(th, 'text-left text-muted-foreground')}>to</th>
                <th className={cn(th, 'text-right')}>moves</th>
                <th className={cn(th, 'min-w-28 text-right')}>m³</th>
                <th className={cn(th, 'min-w-28 text-right')}>t</th>
              </tr>
            </thead>
            <tbody>
              {moves.groups.map((g) => (
                <tr key={`${g.step}|${g.to}`} data-group={groupWords(g)}>
                  <td className="px-2 py-0.5">{g.step}</td>
                  <td className="px-2 py-0.5">{g.to}</td>
                  <td className="px-2 py-0.5 text-right">{g.count.toLocaleString('en-AU')}</td>
                  <td className="px-2 py-0.5 text-right">{valueText(g.bcm, 'm3')}</td>
                  <td className="px-2 py-0.5 text-right">{g.tonnes === null ? '' : valueText(g.tonnes, 't')}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {moves.count <= LISTED ? (
            <table className="mt-2 border-separate border-spacing-0 tabular-nums" data-slot="reserves-move-list">
              <thead>
                <tr>
                  {['block', 'off', 'to', 'm³', 't', 'step', 'line'].map((h, i) => (
                    <th key={h} className={cn(th, i >= 3 && i <= 4 ? 'text-right' : 'text-left', 'text-muted-foreground')}>
                      {h}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {moves.moves.map((m, i) => (
                  <tr key={i} title={m.read || undefined}>
                    <td className="px-2 py-0.5 whitespace-nowrap text-muted-foreground">{m.column.split(' › ').slice(1).join(' › ')}</td>
                    <td className="px-2 py-0.5 whitespace-nowrap">{m.from}</td>
                    <td className="px-2 py-0.5 whitespace-nowrap">
                      {m.to}
                      {m.into && <span className="text-muted-foreground"> ({m.into})</span>}
                    </td>
                    <td className="px-2 py-0.5 text-right">{valueText(m.bcm, 'm3')}</td>
                    <td className="px-2 py-0.5 text-right">{m.tonnes === undefined ? '' : valueText(m.tonnes, 't')}</td>
                    <td className="px-2 py-0.5">{m.step}</td>
                    <td className="px-2 py-0.5 text-muted-foreground">{m.line ?? ''}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <div className="mt-1 text-muted-foreground">Over {LISTED} moves: open a strip or block to list them one by one.</div>
          )}
        </>
      )}
    </div>
  );
}
