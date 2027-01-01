/** The words the Groups page opens with (decision 0149): how each grouping splits the table. Pure, so the app's tests read them. */
import type { GroupingView } from '../bridge';
import { capital, counted, fmt, listed, numbered } from './format.ts';
import type { Said } from './truckSums.ts';

const strong = (words: string) => ({ words, strong: true });
const plain = (words: string) => ({ words });

const MOST_NAMED = 3;
const MOST_GROUPINGS = 3;
/** How each grouping splits the table's leaves: its groups by name with their sizes where they're few, else how many. */
export function groupsLead(groupings: readonly Pick<GroupingView, 'name' | 'groups' | 'leaf_group' | 'counts'>[], leaves: number): Said {
  const made = groupings.filter((g) => g.counts[0] > 0);
  if (!made.length) return [strong('No groups yet'), plain(', so each block is a group of its own.')];
  const out: Said = [];
  made.slice(0, MOST_GROUPINGS).forEach((g, i) => {
    const [groups, , left] = g.counts;
    const sizes = g.groups.map((_, k) => g.leaf_group.filter((x) => x === k).length);
    const named = g.groups.length === groups && groups <= MOST_NAMED && sizes.every((n) => n > 0);
    const alike = sizes.every((n) => n === sizes[0]);
    out.push(plain(i ? ' ' : ''), strong(g.name), plain(` splits ${i === 0 ? `the ${numbered(leaves, 'leaf', 'leaves')}` : 'them'} into `));
    if (!named) out.push(plain(fmt(groups)));
    else if (groups === 1) out.push(plain(`${g.groups[0]} alone`));
    else out.push(plain(alike ? `${listed(g.groups)}, ${fmt(sizes[0])} each` : listed(g.groups.map((n, k) => `${n}, ${fmt(sizes[k])}`))));
    out.push(plain(`${left ? `, with ${fmt(left)} left to ${left === 1 ? 'its block' : 'their blocks'}` : ''}.`));
  });
  if (made.length > MOST_GROUPINGS) out.push(plain(` ${capital(counted(made.length - MOST_GROUPINGS))} more ${made.length - MOST_GROUPINGS === 1 ? 'grouping is' : 'groupings are'} in the rows below.`));
  return out.filter((s) => s.words);
}
