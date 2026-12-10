import { useEffect, useId, useState } from "react";
import type { SheetSettings } from "../../api/contract";
import type { LayoutSummary } from "../../api/types/sheetLayout";
import { ComboBox } from "../../components";
import { useApi } from "../../state/ApiContext";
import { FieldLabel, Help, NumberField } from "./rows";

/** The Classic switch follows the layout choice (§10.1): a Classic-style pick remembers the layout it replaces. */
export function pickLayout(sheet: SheetSettings, id: string, layouts: readonly LayoutSummary[]): Partial<SheetSettings> {
  const classic = (x: string) => layouts.find((l) => l.id === x)?.style === "classic";
  if (!classic(id)) return { layout: id, classicReturn: null };
  return { layout: id, classicReturn: classic(sheet.layout) ? sheet.classicReturn : sheet.layout };
}

/** #87 Settings > CHARACTER SHEET (hidden switch on): the app-wide layout and the art amount for new characters (§9.9, §10). */
export function SheetLayoutRows({ sheet, set }: { sheet: SheetSettings; set: (patch: Partial<SheetSettings>) => void }) {
  const api = useApi();
  const layoutId = useId();
  const [layouts, setLayouts] = useState<LayoutSummary[]>([]);
  useEffect(() => {
    let live = true;
    api.listLayouts().then((l) => { if (live) setLayouts(l.layouts); }).catch(() => undefined);
    return () => { live = false; };
  }, [api]);
  const options = layouts.map((l) => ({ value: l.id, label: l.builtin ? l.name : `${l.name} (my layout)` }));
  if (sheet.layout && !layouts.some((l) => l.id === sheet.layout)) options.push({ value: sheet.layout, label: "Not on this device (Borealis is used)" });
  return (
    <>
      <FieldLabel htmlFor={layoutId}>LAYOUT</FieldLabel>
      <ComboBox id={layoutId} value={sheet.layout} options={options} onChange={(v) => set(pickLayout(sheet, v, layouts))} />
      <Help>Where the blocks go on every character's sheet. Edit layouts on the Character Sheet page.</Help>
      <NumberField label="ART AMOUNT FOR NEW CHARACTERS" value={sheet.artDefault} min={0} max={100} onChange={(n) => set({ artDefault: Math.round(n) })} />
      <Help>0 is plain lines and boxes, 45 is today's look, 100 adds full-page artwork. Each character can change it on the Character Sheet page.</Help>
    </>
  );
}
