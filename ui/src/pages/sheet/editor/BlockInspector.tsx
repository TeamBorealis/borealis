import type { RefObject } from "react";
import type { BlockReport, FrameId, LayoutBlock, LayoutCatalogue, SheetLayout, WhenEmpty } from "../../../api/contract";
import { RangeField, SelectField, SwitchField, TextField } from "./fields";
import {
  betterArrangement, fitLine, fitValues, inspectorTitle, kindOptions, optionValue, readout, smallTextWarning,
} from "./inspectorState";
import { arrangementOf, frameOf, kindOf, titleOf } from "./layoutOps";

export const FRAME_NAMES: Record<FrameId, string> = {
  open: "Open heading (today's look)",
  card: "Card",
  line: "Line",
  classic: "Classic (plain rounded box, caption below)",
};

export interface BlockInspectorProps {
  layout: SheetLayout;
  block: LayoutBlock;
  cat: LayoutCatalogue | null;
  report: BlockReport | undefined;
  provisional: boolean;
  headingRef: RefObject<HTMLHeadingElement>;
  onChange(patch: Partial<LayoutBlock>, message?: string): void;
  onRemove(): void;
}

/** The inspector for the selected block (§11.1). */
export function BlockInspector({ layout, block: b, cat, report, provisional, headingRef, onChange, onRemove }: BlockInspectorProps) {
  const kind = kindOf(cat, b.kind);
  const fit = fitValues(layout, b, cat);
  const line = fitLine(report, fit, provisional);
  const better = betterArrangement(layout, b, cat);
  const warn = smallTextWarning(fit.min, cat);
  const title = titleOf(cat, b);
  const arr = arrangementOf(cat, b);
  const fills = kind?.fit === "fill";
  const baseRange = cat?.grid.baseRange ?? [6, 10];
  const minRange = cat?.grid.minRange ?? [5.5, 8];
  const name = inspectorTitle(b, cat);
  return (
    <section aria-label={`${name} options`}>
      <h2 ref={headingRef} tabIndex={-1}>{name}</h2>
      <div className="le-readout">{readout(b, cat)}</div>
      {line && <div className={`le-fitinfo ${line.tone}`} role="status">{line.text}</div>}
      {!kind && <div className="le-fitinfo warn">This block needs a newer Borealis. Its space prints blank.</div>}
      {kind && (
        <SelectField id="le-arr" label="Arrangement" value={arr}
          options={kind.arrangements.map((a) => ({ value: a.id, label: `${a.classic && !a.name.startsWith("Classic") ? "Classic: " : ""}${a.name} (comfortable ${a.w}×${a.h})` }))}
          onChange={(v) => onChange({ arrangement: v }, `Arrangement: ${kind.arrangements.find((a) => a.id === v)?.name ?? v}.`)} />
      )}
      {better && (
        <div className="le-f">
          <button type="button" className="le-btn" onClick={() => onChange({ arrangement: better.id }, `Arrangement: ${better.name}.`)}>
            Fits better: {better.name}
          </button>
        </div>
      )}
      {kindOptions(b.kind).map((o) => (
        <SelectField key={o.key} label={o.label} value={optionValue(b, o)} options={o.choices}
          onChange={(v) => onChange({ options: { ...(b.options ?? {}), [o.key]: o.numeric ? Number(v) : v } })} />
      ))}
      {fills ? <div className="le-f"><div className="le-help">Write-in lines fill the whole block.</div></div> : <>
        <SwitchField label="Shrink text to fit" checked={fit.shrink} onChange={(v) => onChange({ fit: { ...(b.fit ?? {}), shrink: v } })} />
        <RangeField id="le-base" label="Base text size" value={fit.base} range={baseRange} onCommit={(v) => onChange({ fit: { ...(b.fit ?? {}), base: v } })} />
        <RangeField id="le-min" label="Smallest text allowed" value={fit.min} range={minRange} onCommit={(v) => onChange({ fit: { ...(b.fit ?? {}), min: v } })} />
        {warn && <div className="le-f"><div className="le-help warn" role="note">{warn}</div></div>}
      </>}
      <SelectField id="le-frame" label="Frame" value={frameOf(cat, b)}
        options={(Object.keys(FRAME_NAMES) as FrameId[]).map((f) => ({ value: f, label: FRAME_NAMES[f] }))}
        onChange={(v) => onChange({ frame: v as FrameId })} />
      <TextField id="le-title" label="Title" value={title ?? ""} maxLength={60} placeholder="No title" disabled={title === null}
        onCommit={(v) => onChange({ title: v.trim() ? v.slice(0, 60) : null })} />
      <div className="le-f">
        <label className="le-chk">
          <input type="checkbox" checked={title === null} onChange={(e) => onChange({ title: e.target.checked ? null : kind?.title ?? name })} /> Hide the title
        </label>
      </div>
      <SelectField label="When empty" value={b.whenEmpty ?? "frame"}
        options={[{ value: "frame", label: "Show the frame" }, { value: "blank", label: "Leave the space blank" }]}
        onChange={(v) => onChange({ whenEmpty: v as WhenEmpty })} />
      <div className="le-acts"><button type="button" className="le-btn" onClick={onRemove}>Remove block</button></div>
    </section>
  );
}
