/**
 * A part of a table, wherever the frame has it (decision 0144): in its panel, or in the frame's bars and foot while its
 * tab is in front on the Tables side. Bars docked on Design (`table-panel-bar`) are in the panel, so found there.
 */
export const tableParts = <T extends HTMLElement = HTMLElement>(table: string, sel: string): T[] =>
  [`[data-slot="table-bar"][data-table="${table}"]`, `[data-slot="table-foot"][data-table="${table}"]`, `[data-tool-panel="tables-side"] [data-tool-panel="reserves-table"][data-table="${table}"]`, `[data-tool-panel="reserves-table"][data-table="${table}"]`].flatMap((at) => [
    ...document.querySelectorAll<T>(`${at} ${sel}`),
  ]);

export const tablePart = <T extends HTMLElement = HTMLElement>(table: string, sel: string): T | null => tableParts<T>(table, sel)[0] ?? null;

/** Presses a part on the table's Set up row, its group brought to the front first: Set up's buttons are on no other row. */
export async function pressSetup(table: string, slot: string) {
  const soon = async <T,>(get: () => T | null) => {
    for (let k = 0; k < 200; k++) {
      const got = get();
      if (got) return got;
      await new Promise((r) => setTimeout(r, 50));
    }
    return null;
  };
  (await soon(() => tablePart(table, '[data-ribbon-tab="setup"]')))?.click();
  (await soon(() => tablePart(table, `[data-slot="${slot}"]`)))?.click();
}
