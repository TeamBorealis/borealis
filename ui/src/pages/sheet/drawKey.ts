import type { SheetSettings } from "../../api/types/settings";

/** Character sheet settings that never change the drawn sheet: they steer the Sheet page itself. */
const NOT_DRAWN: ReadonlySet<string> = new Set<keyof SheetSettings>(["autoGenerate", "openAfterSave"]);

/**
 * B-239: a key that changes whenever a saved Character sheet setting changes what the preview draws (theme, paper,
 * layout, art amount, edition, cards...). Every setting counts unless it is in NOT_DRAWN, so a setting added later redraws
 * the preview by default. Equal settings give an equal key, so a save that changes nothing drawn does not render again.
 */
export function sheetDrawKey(sheet: SheetSettings): string {
  return JSON.stringify(Object.entries(sheet).filter(([k]) => !NOT_DRAWN.has(k)));
}
