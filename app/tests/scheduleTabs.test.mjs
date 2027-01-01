// The Schedule side's ribbon tabs (decision 0132): a tab a part, the part each shows, and the mark each carries from the
// scenario's check and its run. Run with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { focusInput, focusPart, groupMark, groupNow, groupOfTab, partOfGroup, partOfTab, SCHEDULE_GROUPS, SCHEDULE_TABS, tabMark, tabOfPart } from '../src/workspace/scheduleSide.ts';

const line = (part, ok, refuses = true, title = part) => ({ part, ok, refuses, title, said: `${title} said` });

test('a tab a part, in the order the ribbon shows them', () => {
  assert.deepEqual(
    SCHEDULE_TABS.map((t) => t.id),
    ['scenario', 'processes', 'equipment', 'dependencies', 'groups', 'dumps', 'hauls', 'trucks', 'play', 'output', 'costs', 'blend', 'cases', 'reporting'],
  );
});

test('the pages in four groups, as agreed (0144)', () => {
  const words = Object.fromEntries(SCHEDULE_GROUPS.map((g) => [g.words, SCHEDULE_TABS.filter((t) => t.group === g.id).map((t) => t.words).join()]));
  assert.deepEqual(words, {
    'Set up': 'Scenario,Processes,Equipment,Dependencies,Groups',
    Haulage: 'Dumps,Hauls,Trucks',
    Results: 'Play,Output,Costs,Blend',
    Decide: 'Cases,Reports',
  });
});

test('a group opens its page last shown, else its first, and stays in front while an input is shown', () => {
  assert.equal(partOfGroup('haulage'), 'dumps');
  assert.equal(partOfGroup('results'), 'play');
  focusPart(null, 'hauls');
  assert.equal(groupNow(), 'haulage');
  focusInput('calendars', 'c1', null);
  assert.equal(groupNow(), 'haulage');
  focusPart(null, 'fields');
  assert.equal(groupNow(), 'decide');
  assert.equal(partOfGroup('haulage'), 'hauls');
  assert.equal(partOfGroup('decide'), 'fields');
  focusPart(null, 'paths');
  assert.equal(partOfGroup('setup'), 'equipment');
  assert.equal(groupOfTab('blend'), 'results');
});

test("a group's mark: how many are to fix on its pages, and only that", () => {
  const page = (words, mark, said) => ({ words, mark: { mark, words: said, tip: `${words} tip` } });
  assert.deepEqual(groupMark([page('Equipment', 'fix', '2'), page('Blend', 'fix', '!'), page('Groups', 'ok', '✓')]), { mark: 'fix', words: '3', tip: 'Equipment: Equipment tip\nBlend: Blend tip' });
  assert.equal(groupMark([page('Output', 'note', 'old'), page('Play', '', '')]).words, '');
});

test('each part shows on its tab: Paths on Equipment, the periods and fields on Reporting', () => {
  assert.equal(tabOfPart('settings'), 'scenario');
  assert.equal(tabOfPart('paths'), 'equipment');
  assert.equal(tabOfPart('rates'), 'equipment');
  assert.equal(tabOfPart('equipment'), 'equipment');
  assert.equal(tabOfPart('periods'), 'reporting');
  assert.equal(tabOfPart('fields'), 'reporting');
  assert.equal(tabOfPart('results'), 'output');
  assert.equal(tabOfPart('play'), 'play');
});

test('Reporting opens the sheet last shown; every other tab its first part', () => {
  assert.equal(partOfTab('scenario'), 'settings');
  assert.equal(partOfTab('equipment'), 'equipment');
  focusPart(null, 'fields');
  assert.equal(partOfTab('reporting'), 'fields');
  focusPart(null, 'periods');
  assert.equal(partOfTab('reporting'), 'periods');
});

test("the check's marks: how many to fix, a note, a tick, nothing where the check says nothing", () => {
  const lines = [line('rates', false), line('rates', false), line('calendars', true), line('table', true), line('paths', false, false), line('equipment', true)];
  // Equipment holds the rates (0149), so what's wrong with them is to fix there, ahead of a path's note.
  assert.deepEqual(tabMark('equipment', lines, null, false), { mark: 'fix', words: '2', tip: 'rates: rates said\nrates: rates said' });
  // The inputs and the table count on Scenario.
  assert.equal(tabMark('scenario', lines, null, false).mark, 'ok');
  // A path line that doesn't stop a run notes Equipment, which holds the paths.
  assert.deepEqual(tabMark('equipment', lines.slice(2), null, false), { mark: 'note', words: '!', tip: 'paths: paths said' });
  assert.deepEqual(tabMark('processes', lines, null, false), { mark: '', words: '', tip: '' });
  assert.deepEqual(tabMark('play', lines, null, true), { mark: '', words: '', tip: '' });
});

test('Trucks carries the cycle times too, and says when its run is old', () => {
  assert.equal(tabOfPart('trucks'), 'trucks');
  const lines = [line('trucks', true), line('cycles', false)];
  assert.equal(tabMark('trucks', lines, null, true).mark, 'fix');
  const ok = [line('trucks', true), line('cycles', true)];
  assert.equal(tabMark('trucks', ok, null, true, null, { id: 'a', old: null }).mark, 'ok');
  assert.deepEqual(tabMark('trucks', ok, null, true, null, { id: 'a', old: 'Rates has changed since' }), { mark: 'note', words: 'old', tip: 'Rates has changed since: Run it again' });
  // Not run, there is no run to be old.
  assert.equal(tabMark('trucks', ok, null, false, null, { id: 'a', old: 'x' }).mark, 'ok');
});

test('Dumps carries where waste goes and what opens each dump, and says when its run is old', () => {
  assert.equal(tabOfPart('dumps'), 'dumps');
  assert.equal(tabMark('dumps', [line('tips', true), line('releases', false)], null, true).mark, 'fix');
  const ok = [line('dumps', true), line('tips', true), line('releases', true)];
  const mark = (changed, ran = true) => tabMark('dumps', ok, null, ran, null, null, null, { id: 'a', changed });
  assert.equal(mark([]).mark, 'ok');
  assert.deepEqual(mark(['Dumps has changed since']), { mark: 'note', words: 'old', tip: 'Dumps has changed since\nRun it again' });
  assert.equal(mark(['Dumps has changed since'], false).mark, 'ok');
  // The dumps are the page's; the calendars stay with the scenario.
  assert.equal(tabMark('scenario', ok, null, true).mark, '');
});

test('Hauls carries the roads and the truck speeds, and says when its run is old', () => {
  assert.equal(tabOfPart('hauls'), 'hauls');
  assert.equal(tabMark('hauls', [line('roads', true), line('speeds', false)], null, true).mark, 'fix');
  const ok = [line('roads', true)];
  assert.equal(tabMark('hauls', ok, null, true, null, null, null, { id: 'a', changed: [] }).mark, 'ok');
  assert.equal(tabMark('hauls', ok, null, true, null, null, null, { id: 'a', changed: ['Haul road has changed since'] }).words, 'old');
  assert.equal(tabMark('scenario', ok, null, true).mark, '');
  // With no roads the check says nothing of them, and nor does the tab.
  assert.equal(tabMark('hauls', [line('trucks', true)], null, true).mark, '');
});

test('Costs is a tab of its own, and a cost keeps no run back', () => {
  assert.equal(tabOfPart('costs'), 'costs');
  assert.equal(partOfTab('costs'), 'costs');
  assert.equal(tabMark('costs', [line('rates', false)], null, true).mark, '');
});

test('Cases says how many are to run, else how many there are', () => {
  assert.equal(tabOfPart('cases'), 'cases');
  const mark = (more) => tabMark('cases', [], null, false, null, null, { id: 'a', cases: 2, runs: 8, toRun: 0, changed: null, ...more });
  assert.deepEqual(tabMark('cases', [], null, true), { mark: '', words: '', tip: '' });
  assert.equal(mark({ cases: 0, runs: 0 }).words, '');
  assert.equal(mark({}).words, '2');
  assert.equal(mark({ cases: 0 }).mark, 'ok');
  assert.deepEqual(mark({ toRun: 8, changed: 'Rates' }), { mark: 'note', words: '8 to run', tip: 'Rates: Run cases' });
});

test('Output says not run, or the month the run is done; Reporting counts its fields or notes what it cannot read', () => {
  assert.equal(tabMark('output', [], null, false).words, 'not run');
  // 59 days from 1 January 2027 is 1 March 2027.
  const results = { start: '2027-01-01', end_hour: 59 * 24, reporting_said: '', fields_said: [], fields: [{ name: 'ash', process: 'Coal dig', rule: 'weighted by tonnes' }] };
  const done = tabMark('output', [], results, true);
  assert.equal(done.words, 'Mar 2027');
  assert.equal(done.tip, 'Done 1 Mar 2027');
  // A run older than its setup says so, each change named, before when it's done (0138); one not made yet is only not run.
  const old = (changed, ran = true) => tabMark('output', [], results, ran, null, null, null, { id: 'a', changed });
  assert.deepEqual(old([]), done);
  assert.deepEqual(old(['Rates has changed since', 'Calendars has changed since']), { mark: 'note', words: 'old', tip: 'Rates has changed since\nCalendars has changed since\nRun it again' });
  assert.equal(old(['Rates has changed since'], false).words, 'not run');
  assert.deepEqual(tabMark('reporting', [], results, true), { mark: '', words: '1', tip: 'ash, by Coal dig: weighted by tonnes' });
  assert.equal(tabMark('reporting', [], { ...results, reporting_said: 'no periods table' }, true).mark, 'note');
});
