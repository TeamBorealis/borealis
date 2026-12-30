/**
 * More options for the selected block (§11 redesign, variant A): beside its bar, so the block stays in view. The fit as the
 * only status (and the engine's warnings, which never show on hover), the kind's own options, text size, the frame as four
 * small pictures, the title and what prints when empty. Every change is one undo step.
 */
import { useEffect, useId, useState } from "react";
import type { BlockReport, FrameId, LayoutBlock, LayoutCatalogue, SheetLayout, WhenEmpty } from "../../../api/contract";
import { ComboBox } from "../../../components/controls/Controls";
import { fitStatus, fitValues, kindOptions, minRange, optionValue, shrinkFurther, smallTextWarning, type FitValues, type KindOption } from "./inspectorState";
import { frameOf, blockName, kindOf, titleOf } from "./layoutOps";

export const FRAME_NAMES: Record<FrameId, string> = { open: "Open", card: "Card", line: "Line", classic: "Classic" };
const FRAMES = Object.keys(FRAME_NAMES) as FrameId[];

/** Short choices are buttons side by side; long ones a drop-down. */
const SEG_LABEL_MAX = 16;
const segmented = (o: KindOption): boolean => o.choices.length <= 3 && o.choices.every((c) => c.label.length <= SEG_LABEL_MAX);

function Seg({ label, value, choices, onChange }: { label: string; value: string; choices: { value: string; label: string }[]; onChange(v: string): void }) {
  return (
    <div className="le-seg" role="group" aria-label={label}>
      {choices.map((c) => <button key={c.value} type="button" aria-pressed={c.value === value} onClick={() => { if (c.value !== value) onChange(c.value); }}>{c.label}</button>)}
    </div>
  );
}

/** A point-size slider that keeps its value when the change ends. */
function SizeRow({ label, name, value, range, onCommit }: { label: string; name: string; value: number; range: readonly [number, number]; onCommit(v: number): void }) {
  const id = useId();
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => { if (Math.abs(draft - value) > 1e-6) onCommit(draft); };
  return (
    <div className="le-mrow">
      <label htmlFor={id}>{label}</label>
      <input id={id} type="range" min={range[0]} max={range[1]} step={0.1} value={draft} aria-label={name} aria-valuetext={`${draft.toFixed(1)} point`}
        onChange={(e) => setDraft(Number(e.target.value))} onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
      <output htmlFor={id}>{draft.toFixed(1)} pt</output>
    </div>
  );
}

function TitleRow({ value, hidden, fallback, onChange }: { value: string; hidden: boolean; fallback: string; onChange(title: string | null): void }) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => { if (draft !== value) onChange(draft.trim() ? draft.slice(0, 60) : null); };
  return (
    <div className="le-trow">
      <input type="text" aria-label="Title" value={draft} maxLength={60} placeholder="No title" disabled={hidden}
        onChange={(e) => setDraft(e.target.value)} onBlur={commit} onKeyDown={(e) => { if (e.key === "Enter") commit(); }} />
      <label className="le-chk"><input type="checkbox" checked={hidden} onChange={(e) => onChange(e.target.checked ? null : fallback)} /> Hide</label>
    </div>
  );
}

export interface BlockMoreProps {
  layout: SheetLayout;
  block: LayoutBlock;
  cat: LayoutCatalogue | null;
  report: BlockReport | undefined;
  onChange(patch: Partial<LayoutBlock>, message?: string): void;
}

export function BlockMore({ layout, block: b, cat, report, onChange }: BlockMoreProps) {
  const name = blockName(cat, b);
  const kind = kindOf(cat, b.kind);
  const fit = fitValues(layout, b, cat);
  const status = fitStatus(report, fit);
  const warn = smallTextWarning(fit.min, cat);
  const further = shrinkFurther(report, fit, cat);
  const title = titleOf(cat, b);
  const frame = frameOf(cat, b);
  const fitPatch = (p: Partial<FitValues>) => onChange({ fit: { ...(b.fit ?? {}), ...p } });
  return (
    <>
      <div className="le-mh"><b>{name}</b>{status && <span className={`le-fit ${status.tone}`} role="status">{status.text}</span>}</div>
      {!kind && <p className="le-help warn">This block needs a newer Borealis. Its space prints blank.</p>}
      {report?.warnings.map((w) => <p key={w} className="le-help warn" role="note">{w}</p>)}
      {kindOptions(b.kind).map((o) => {
        const set = (v: string) => onChange({ options: { ...(b.options ?? {}), [o.key]: o.numeric ? Number(v) : v } });
        return (
          <div key={o.key}>
            <div className="le-fl">{o.label}</div>
            {segmented(o)
              ? <Seg label={o.label} value={optionValue(b, o)} choices={o.choices} onChange={set} />
              : <ComboBox aria-label={o.label} value={optionValue(b, o)} options={o.choices} onChange={set} />}
          </div>
        );
      })}
      <div className="le-fl">Text size</div>
      {kind?.fit === "fill" ? <p className="le-help">Write-in lines fill the whole block.</p> : <>
        <SizeRow label="Size" name="Base text size" value={fit.base} range={cat?.grid.baseRange ?? [6, 10]} onCommit={(v) => fitPatch({ base: v })} />
        <SizeRow label="Smallest" name="Smallest text allowed" value={fit.min} range={minRange(cat)} onCommit={(v) => fitPatch({ min: v })} />
        <div className="le-mrow sw">
          <span id={`${b.id}-shrink`}>Shrink to fit</span>
          <button type="button" role="switch" aria-checked={fit.shrink} aria-labelledby={`${b.id}-shrink`} className="le-sw" onClick={() => fitPatch({ shrink: !fit.shrink })} />
        </div>
        {further && <button type="button" className="le-wide" onClick={() => fitPatch(further)}>Shrink until it fits</button>}
        {warn && <p className="le-help warn" role="note">{warn}</p>}
      </>}
      <div className="le-fl">Frame</div>
      <div className="le-tiles" role="group" aria-label="Frame">
        {FRAMES.map((f) => (
          <button key={f} type="button" className="le-tile" aria-pressed={frame === f} onClick={() => { if (frame !== f) onChange({ frame: f }); }}>
            <span className={`le-fpic ${f}`} aria-hidden="true"><b /></span>{FRAME_NAMES[f]}
          </button>
        ))}
      </div>
      <div className="le-fl">Title</div>
      <TitleRow value={title ?? ""} hidden={title === null} fallback={kind?.title ?? name} onChange={(t) => onChange({ title: t })} />
      <div className="le-fl">When empty</div>
      <Seg label="When empty" value={b.whenEmpty ?? "frame"} choices={[{ value: "frame", label: "Show the frame" }, { value: "blank", label: "Leave blank" }]}
        onChange={(v) => onChange({ whenEmpty: v as WhenEmpty })} />
    </>
  );
}
