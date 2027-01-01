import type { ByPeriod, ScenarioToRead } from '@/bridge';
import { Select, TextButton } from '@/design-system/kit';
import { focusPart, openSchedule } from '@/workspace/scheduleSide';
import { EVERY, EVERY_WORDS, scenarioFor } from './periodSplit';

/**
 * By when dug (decision 0153), under the grid's Group by: its rows split by the months, quarters or years a scenario's
 * last run dug them in, over the groups. Not there till the project has a scenario.
 */
export function WhenDug({ table, scenarios, by, onChange }: { table: string; scenarios: readonly ScenarioToRead[]; by: ByPeriod | null; onChange: (by: ByPeriod | null) => void }) {
  const run = scenarios.filter((s) => s.run !== null);
  const first = scenarioFor(table, scenarios);
  if (scenarios.length === 0 && !by) return null;
  return (
    <div className="mt-3 flex flex-col gap-1" data-slot="when-dug">
      <span className="text-muted-foreground">When dug</span>
      <Select
        value={by?.every ?? ''}
        disabled={!by && !first}
        aria-label="Split the rows by when they were dug"
        title={first ? "Each row split into what the scenario's last run dug of it in each period, and the formulas worked out on each part" : 'Run a scenario first: none has dates yet'}
        onChange={(e) => {
          const every = EVERY.find((v) => v === e.target.value);
          const scenario = by?.scenario ?? first?.id;
          onChange(every && scenario ? { scenario, every } : null);
        }}
      >
        <option value="">All together</option>
        {EVERY.map((e) => (
          <option key={e} value={e}>
            By {EVERY_WORDS[e].toLowerCase()}
          </option>
        ))}
      </Select>
      {by && (run.length > 1 || !run.some((s) => s.id === by.scenario)) && (
        <Select value={by.scenario} aria-label="The scenario whose last run dug them" onChange={(e) => onChange({ ...by, scenario: e.target.value })}>
          {!run.some((s) => s.id === by.scenario) && <option value={by.scenario}>{scenarios.find((s) => s.id === by.scenario)?.name ?? 'Deleted'} (not run)</option>}
          {run.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </Select>
      )}
      {by && (
        <TextButton
          className="self-start"
          title="Which process carries each field: a field no process digs is shared over the periods by its process there, else by the hours worked"
          onClick={() => {
            openSchedule(by.scenario);
            focusPart(by.scenario, 'fields');
          }}
        >
          Reporting fields…
        </TextButton>
      )}
    </div>
  );
}
