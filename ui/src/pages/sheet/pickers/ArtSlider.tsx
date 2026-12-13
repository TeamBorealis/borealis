import { type KeyboardEvent, useId } from "react";
import "./pickers.css";
import type { InkUse } from "../../../api/types/sheetLayout";
import { ART_TICKS, clampArt, inkUseLine } from "./inkUse";

export interface ArtSliderProps {
  value: number;
  /** Every step while dragging or pressing keys (live preview). */
  onChange(v: number): void;
  /** The value to keep: pointer released, or a key step. */
  onCommit?(v: number): void;
  inkUse: InkUse | null;
  /** Add the PDF size to the hint (the editor only, U22). */
  showPdfKb?: boolean;
  label?: string;
  /** A heading next to the slider already says what it is: keep the label for screen readers only. */
  hideLabel?: boolean;
  id?: string;
}

/** Keyboard steps (§15): arrows by 1, Page Up/Down by 10, Home/End to the ends. */
const KEY_STEP: Record<string, (v: number) => number> = {
  ArrowRight: (v) => v + 1,
  ArrowUp: (v) => v + 1,
  ArrowLeft: (v) => v - 1,
  ArrowDown: (v) => v - 1,
  PageUp: (v) => v + 10,
  PageDown: (v) => v - 10,
  Home: () => 0,
  End: () => 100,
};

/** The value plus the ink-use line, for screen readers. */
export function artValueText(value: number, inkUse: InkUse | null): string {
  const tick = ART_TICKS.find((t) => t.value === value);
  const head = tick ? `${value}, ${tick.label}` : String(value);
  return inkUse ? `${head}. ${inkUseLine(inkUse)}` : head;
}

/** Art amount (§9.9): a smooth 0-100 slider with ticks Plain / Today's look / Rich and the ink-use line. */
export function ArtSlider({ value, onChange, onCommit, inkUse, showPdfKb, label = "Art amount", hideLabel, id }: ArtSliderProps) {
  const auto = useId();
  const inputId = id ?? `${auto}-art`;
  const hintId = `${inputId}-ink`;
  const ticksId = `${inputId}-ticks`;
  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    const step = KEY_STEP[e.key];
    if (!step) return;
    e.preventDefault();
    const next = clampArt(step(value));
    if (next === value) return;
    onChange(next);
    onCommit?.(next);
  };
  const commit = (v: number) => onCommit?.(clampArt(v));
  return (
    <div className="sl-art">
      <label className={hideLabel ? "sr-only" : "sl-label"} htmlFor={inputId}>{label}</label>
      <div className="sl-art-row">
        <input
          id={inputId}
          type="range"
          min={0}
          max={100}
          step={1}
          value={value}
          list={ticksId}
          aria-valuetext={artValueText(value, inkUse)}
          aria-describedby={hintId}
          onKeyDown={onKey}
          onChange={(e) => onChange(clampArt(Number(e.target.value)))}
          onPointerUp={(e) => commit(Number((e.target as HTMLInputElement).value))}
          onBlur={(e) => commit(Number(e.target.value))}
        />
        <output className="sl-art-value" htmlFor={inputId}>{value}</output>
      </div>
      <datalist id={ticksId}>{ART_TICKS.map((t) => <option key={t.value} value={t.value} label={t.label} />)}</datalist>
      <div className="sl-art-ticks" aria-hidden="true">{ART_TICKS.map((t) => <span key={t.value}>{t.label}</span>)}</div>
      <p className="sl-hint" id={hintId}>{inkUse ? inkUseLine(inkUse, showPdfKb) : " "}</p>
    </div>
  );
}
