import type { ComposedPreview, DesignInfo } from "../../../api/contract";

export interface StatusBarProps {
  preview: ComposedPreview | null;
  info: DesignInfo | null;
  notOnSheet: string[];
  classic: boolean;
}

/** "Prints 3 pages", the overflow summary and what is not on the sheet (§11.1). */
export function statusParts(preview: ComposedPreview | null, notOnSheet: string[]): { text: string; tone: "ok" | "warn" }[] {
  const out: { text: string; tone: "ok" | "warn" }[] = [];
  if (preview) {
    const n = preview.pageCount;
    out.push({ text: `Prints ${n} ${n === 1 ? "page" : "pages"}`, tone: "ok" });
    const over = preview.blocks.filter((b) => b.overflow > 0 || b.printedWholeOn !== null);
    if (over.length) out.push({ text: `${over.length} ${over.length === 1 ? "block continues" : "blocks continue"} on another page`, tone: "warn" });
    else if (!preview.provisional) out.push({ text: "Everything fits", tone: "ok" });
  }
  if (notOnSheet.length) out.push({ text: `Not on the sheet: ${notOnSheet.join(", ")}`, tone: "warn" });
  return out;
}

/** "Design: Evoker (Auto)" or "Design: Wizard". */
export function designStatus(info: DesignInfo | null, classic: boolean): string | null {
  if (classic) return "Classic sheet: black and white";
  if (!info) return null;
  const name = info.design.label.split(" · ").pop() ?? info.design.name;
  return `Design: ${name}${info.choice === "auto" ? " (Auto)" : ""}`;
}

export function StatusBar({ preview, info, notOnSheet, classic }: StatusBarProps) {
  const design = designStatus(info, classic);
  return (
    <footer className="le-status" aria-label="Layout status">
      {statusParts(preview, notOnSheet).map((x) => <span key={x.text} className={x.tone}>{x.text}</span>)}
      {preview?.provisional && <span className="le-muted">Fit measurements arrive with the next engine update</span>}
      <span className="le-grow" />
      {design && <span>{design}</span>}
    </footer>
  );
}
