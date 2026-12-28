// The Blend page's Flow sheet (decision 0135, CB5): the coal's boxes and ribbons from pit to trains by hand, with a plant,
// without its hours and without one; coal sold past it; too many seams drawn as one; what's drawn, and a box's figures. Run
// with `pnpm test`.
import assert from 'node:assert/strict';
import test from 'node:test';
import { BOX, boxWords, drawFlow, factsOf, flowOf, heldWords, sizeOf } from '../src/panels/flowSums.ts';

const near = (got, want, within = 1e-6) => assert.ok(Math.abs(got - want) <= within, `${got} is not ${want}`);
const pile = (kind, name, start, into, out, room = null) => ({ kind, name, start, into, out, end: start + into - out, room });
const made = (ideal, plan, ash) => ({ tonnes: ideal, qualities: [ash], densest: 1.4, cut_costs: 0, why: '', specs: [{ came_to: ash, worth: 0, unmet: false }], plan: { at_densities: plan, by_rules: plan, tonnes: plan, qualities: [ash], why: '', specs: [{ came_to: ash, worth: 0, unmet: false }] } });
const coal = (source, group, dug, start, end, into, rejects) => ({ source, tonnes: dug, stone: 0, on_default: 0, raw: [20], reserves: [null], into, rejects, not_placed: 0, water: 0, clean: null, plan: { group, into, rejects, not_placed: 0, water: 0, start, end } });
const campaign = (group, density, fed, product, tonnes) => ({ group, density, second_density: null, from: '2027-01-01 00:00', to: '2027-01-10 00:00', starts: 0, days: 9, fed, lots: [{ product, tonnes, qualities: [9] }] });
// Two seams piled together and one apart. January: 90 of 120 kt washed on hours; 6 kt of the clean Lower is sold unwashed.
const jan = {
  label: '2027-01', from: '2027-01-01', to: '2027-01-31',
  made: [made(50_000, 40_000, 9), made(20_000, 20_000, 20)],
  coal: [coal('Rider', 'Rider + Upper', 30_000, 0, 10_000, [10_000, 4_000], 6_000), coal('Upper', 'Rider + Upper', 50_000, 5_000, 25_000, [18_000, 4_000], 8_000), coal('Lower', 'Lower', 40_000, 0, 4_000, [12_000, 12_000], 12_000)],
  campaigns: [campaign('Rider + Upper', 1.4, 50_000, 'Coking', 28_000), campaign('Lower', 1.6, 20_000, 'Thermal', 14_000), campaign('Lower', 1.4, 10_000, 'Coking', 12_000)],
  run: { hours: 500, could_wash: 80_000, washed: 80_000, held: 'Hours', shut: [], trains: 70_000, railed: 55_000, piles: [pile('ROM', 'Rider + Upper', 5_000, 80_000, 50_000, 30_000), pile('ROM', 'Lower', 0, 40_000, 36_000), pile('Product', 'Coking', 0, 40_000, 35_000), pile('Product', 'Thermal', 0, 20_000, 20_000)], balance: [] },
};
// February: nothing dug, the piles washed.
const feb = {
  label: '2027-02', from: '2027-02-01', to: '2027-02-28',
  made: [made(0, 20_000, 10), made(0, 6_000, 22)],
  coal: [coal('Rider', 'Rider + Upper', 0, 10_000, 0, [7_000, 0], 3_000), coal('Upper', 'Rider + Upper', 0, 25_000, 0, [13_000, 2_000], 10_000), coal('Lower', 'Lower', 0, 4_000, 0, [0, 4_000], 0)],
  campaigns: [campaign('Rider + Upper', 1.4, 35_000, 'Coking', 20_000), campaign('Lower', 1.6, 4_000, 'Thermal', 6_000)],
  run: { hours: 450, could_wash: 72_000, washed: 39_000, held: 'Coal', shut: [], trains: 70_000, railed: 31_000, piles: [pile('ROM', 'Rider + Upper', 35_000, 0, 35_000, 30_000), pile('ROM', 'Lower', 4_000, 0, 4_000), pile('Product', 'Coking', 5_000, 20_000, 25_000), pile('Product', 'Thermal', 0, 6_000, 6_000)], balance: [] },
};
const VIEW = {
  state: { blended: true, by: 'month', changed: null, mode: '' }, planned: true, rated: true,
  qualities: [{ name: 'ash', approximate: false }],
  products: [{ name: 'Coking', rank: 1, highest_cut: null, cut_read_as: null, specs: [{ quality: 'Ash', least: null, most: 10 }] }, { name: 'Thermal', rank: 2, highest_cut: null, cut_read_as: null, specs: [] }],
  periods: [jan, feb],
};
const link = (flow, from, to) => flow.links.find((l) => l.from === from && l.to === to)?.tonnes ?? 0;
const box = (flow, id) => flow.boxes.find((b) => b.id === id);
const fact = (view, at, id, words) => factsOf(view, at, box(flowOf(view, at), id)).find((f) => f.words === words)?.value;

test('a month from pit to trains, with coal sold past the plant', () => {
  const f = flowOf(VIEW, 0);
  assert.deepEqual(f.stages, ['Dug', 'ROM piles', 'Washed', 'Made', 'Railed']);
  assert.deepEqual(['coal:Rider', 'coal:Upper'].map((s) => link(f, s, 'pile:Rider + Upper')), [30_000, 50_000]);
  assert.deepEqual([link(f, 'pile:Rider + Upper', 'plant'), link(f, 'pile:Lower', 'plant'), link(f, 'pile:Lower', 'past')], [50_000, 30_000, 6_000]);
  assert.deepEqual([link(f, 'plant', 'product:Coking'), link(f, 'plant', 'product:Thermal'), link(f, 'past', 'product:Thermal'), link(f, 'plant', 'rejects')], [40_000, 14_000, 6_000, 26_000]);
  assert.deepEqual([link(f, 'product:Coking', 'trains'), box(f, 'trains').tonnes, box(f, 'product:Coking').left, box(f, 'pile:Rider + Upper').left], [35_000, 55_000, 5_000, 35_000]);
  assert.deepEqual([boxWords(box(f, 'plant'), f), boxWords(box(f, 'pile:Lower'), f), boxWords(box(f, 'coal:Rider'), f)], ['80 kt washed', '4 kt left', '30 kt']);
  assert.match(heldWords(VIEW, 0), /every hour it had/);
});

test("over the run what moved adds up, and a pile is as its last month left it", () => {
  const [a, b, run] = [flowOf(VIEW, 0), flowOf(VIEW, 1), flowOf(VIEW, null)];
  for (const l of run.links) near(l.tonnes, link(a, l.from, l.to) + link(b, l.from, l.to));
  assert.deepEqual([box(run, 'pile:Rider + Upper').left, box(run, 'product:Coking').left], [0, 0]);
  // Nothing dug in February: the seams aren't drawn, their piles are.
  assert.deepEqual(b.boxes.filter((x) => x.stage < 2).map((x) => x.id), ['pile:Rider + Upper', 'pile:Lower']);
});

test('with no feed rate it ends at product, and with no plant it is the ideal', () => {
  const campaigns = structuredClone({ ...VIEW, rated: false, periods: [jan] });
  campaigns.periods[0].run = null;
  campaigns.periods[0].coal[2].plan.not_placed = 4_000;
  for (const c of campaigns.periods[0].coal.slice(0, 2)) c.plan.not_placed = 15_000;
  const f = flowOf(campaigns, null);
  assert.deepEqual([f.stages, box(f, 'trains'), box(f, 'pile:Lower').left], [['Dug', 'Feed groups', 'Washed', 'Made'], undefined, null]);
  assert.deepEqual([link(f, 'pile:Rider + Upper', 'plant'), link(f, 'pile:Lower', 'past')], [50_000, 6_000]);
  assert.equal(fact(campaigns, null, 'coal:Lower', 'Not placed'), '4 kt');
  const ideal = { ...VIEW, planned: false, rated: false, periods: [{ ...jan, campaigns: [], run: null, coal: jan.coal.map((c) => ({ ...c, not_placed: 1_000, plan: null })), made: jan.made.map((m) => ({ ...m, plan: null })) }] };
  const g = flowOf(ideal, null);
  assert.deepEqual([g.stages, link(g, 'coal:Rider', 'plant'), link(g, 'plant', 'product:Coking')], [['Dug', 'Washed', 'Made'], 29_000, 50_000]);
  assert.equal(heldWords(ideal, 0), '');
});

test("a box's figures: on the pile, what it made, its limits and its densities", () => {
  assert.deepEqual(factsOf(VIEW, 0, box(flowOf(VIEW, 0), 'pile:Rider + Upper')).map((f) => [f.words, f.value, !!f.over]), [['On it at the start', '5 kt', false], ['Dug on to it', '80 kt', false], ['Taken off it', '50 kt', false], ['Left on it', '35 kt', true], ['Room for', '30 kt', false]]);
  assert.deepEqual(['On its pile at the start', 'Dug', 'Washed, or sold past the plant', 'Left on its pile', 'Coking made of it', 'Rejects'].map((w) => fact(VIEW, 0, 'coal:Upper', w)), ['5 kt', '50 kt', '30 kt', '25 kt', '18 kt', '8 kt']);
  // 40 kt at 9 and 20 at 10.
  assert.deepEqual([fact(VIEW, null, 'product:Coking', 'Ash (at most 10)'), fact(VIEW, null, 'product:Coking', 'From Upper'), fact(VIEW, null, 'product:Thermal', 'Of it, sold past the plant')], ['9.33', '31 kt', '6 kt']);
  // 119 of 152 kt; 40 + 14 + 20 + 6 kt of product from it.
  assert.deepEqual(['Washed', 'Hours used', 'Product from what it washed', 'At 1.4', 'At 1.6'].map((w) => fact(VIEW, null, 'plant', w)), ['119 kt', '78 %', '67 %', '95 kt, 3 campaigns', '24 kt, 2 campaigns']);
  assert.deepEqual([fact(VIEW, null, 'trains', 'Railed in all'), fact(VIEW, null, 'trains', 'The most the trains take'), fact(VIEW, 0, 'rejects', 'Of what was washed')], ['86 kt', '140 kt', '33 %']);
});

test('past eight seams the smallest are drawn as one, the same ones every month', () => {
  const seams = Array.from({ length: 12 }, (_, k) => coal(`S${k + 1}`, `S${k + 1}`, 1_000 * (k + 1), 0, 0, [500 * (k + 1), 0], 500 * (k + 1)));
  const many = { ...VIEW, planned: false, rated: false, periods: [{ ...jan, coal: seams, campaigns: [], run: null }, { ...feb, coal: [seams[0], seams[11]], campaigns: [], run: null }] };
  const f = flowOf(many, 0);
  const rest = f.boxes.find((b) => b.id === 'coal:5 others');
  assert.deepEqual([f.boxes.filter((b) => b.stage === 0).length, rest.tonnes, rest.members], [8, 15_000, ['S1', 'S2', 'S3', 'S4', 'S5']]);
  near(f.links.filter((l) => l.to === 'plant').reduce((a, l) => a + l.tonnes, 0), 78_000);
  assert.deepEqual(flowOf(many, 1).boxes.filter((b) => b.stage === 0).map((b) => b.id), ['coal:5 others', 'coal:S12']);
  assert.equal(factsOf(many, 0, rest)[0].value, '15 kt');
});

test('drawn to one scale: a ribbon as wide as its tonnes, inside its boxes, no box over another', () => {
  const size = sizeOf([flowOf(VIEW, 0), flowOf(VIEW, 1)]);
  // Thermal, its pile and Lower gone from February: fewer boxes must not change its scale.
  const thin = structuredClone(VIEW);
  thin.periods[1].run.piles = thin.periods[1].run.piles.filter((p) => p.name !== 'Thermal' && p.name !== 'Lower');
  thin.periods[1].made[1] = made(0, 0, null);
  for (const at of [0, 1]) {
    const f = flowOf(VIEW, at);
    const d = drawFlow(f, 900, size);
    for (const l of d.links) near(l.wide, Math.max(1, l.tonnes * d.scale));
    for (const b of d.boxes) {
      for (const side of ['from', 'to']) assert.ok(d.links.filter((l) => l[side] === b.id).reduce((a, l) => a + l.wide, 0) <= b.high + 1e-6, `${b.id} is thinner than its ribbons`);
      assert.ok(b.x >= 0 && b.x + BOX <= 900 && b.y >= 0 && b.y + b.high <= d.height, `${b.id} is off the page`);
      for (const c of d.boxes) if (c !== b && c.stage === b.stage) assert.ok(c.y >= b.y + b.high + 20 || b.y >= c.y + c.high + 20, `${b.id} is on ${c.id}`);
    }
    assert.ok(!d.links.some((l) => /NaN|Infinity/.test(l.path)));
  }
  const [jan1, feb1] = [flowOf(thin, 0), flowOf(thin, 1)];
  const both = sizeOf([jan1, feb1]);
  assert.ok(sizeOf([feb1]).boxes < both.boxes);
  assert.equal(drawFlow(jan1, 900, both).scale, drawFlow(feb1, 900, both).scale, 'one scale for every month');
});
