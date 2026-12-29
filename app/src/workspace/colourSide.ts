// The Colour by card open or not, and which the Schedule side's pit shows: the run as it plays, or a planner's own colours
// (decision 0140). Kept here so the bar over the view, the right-click menu and the stage all read one answer.
let card = false;
let own = false;
const listeners = new Set<() => void>();
const say = () => {
  for (const f of listeners) f();
};
export const onColourSide = (f: () => void) => {
  listeners.add(f);
  return () => {
    listeners.delete(f);
  };
};
export const colourCardOpen = () => card;
export function openColourCard(open: boolean) {
  if (open === card) return;
  card = open;
  say();
}
/** Whether the pit on the Schedule side shows the planner's colours in place of the run. */
export const pitInOwnColours = () => own;
export function showOwnColours(next: boolean) {
  if (next === own) return;
  own = next;
  say();
}
