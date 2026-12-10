import { type ReactNode, useEffect, useId, useState } from "react";
import { ComboBox } from "../../../components/controls/Controls";

/** A labelled point-size slider that keeps its value only when the change ends (one undo step per change). */
export function RangeField({ id, label, value, range, onCommit, step = 0.1, unit = "pt" }: {
  id?: string; label: string; value: number; range: readonly [number, number]; onCommit(v: number): void; step?: number; unit?: string;
}) {
  const auto = useId();
  const inputId = id ?? `${auto}-r`;
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => { if (Math.abs(draft - value) > 1e-6) onCommit(draft); };
  return (
    <div className="le-f">
      <label htmlFor={inputId}>{label}</label>
      <div className="le-rng">
        <input id={inputId} type="range" min={range[0]} max={range[1]} step={step} value={draft}
          aria-valuetext={`${draft.toFixed(1)} point`}
          onChange={(e) => setDraft(Number(e.target.value))}
          onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
        <output htmlFor={inputId}>{draft.toFixed(1)} {unit}</output>
      </div>
    </div>
  );
}

/** A labelled select. */
export function SelectField({ id, label, value, options, onChange, help }: {
  id?: string; label: string; value: string; options: { value: string; label: string }[]; onChange(v: string): void; help?: ReactNode;
}) {
  const auto = useId();
  const selId = id ?? `${auto}-s`;
  return (
    <div className="le-f">
      <label htmlFor={selId}>{label}</label>
      <ComboBox id={selId} value={value} options={options} onChange={onChange} />
      {help && <div className="le-help">{help}</div>}
    </div>
  );
}

/** A text field that keeps its value on blur or Enter (one undo step per edit). */
export function TextField({ id, label, value, maxLength, placeholder, onCommit, disabled, multiline }: {
  id?: string; label: string; value: string; maxLength: number; placeholder?: string; onCommit(v: string): void; disabled?: boolean; multiline?: boolean;
}) {
  const auto = useId();
  const inputId = id ?? `${auto}-t`;
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => { if (draft !== value) onCommit(draft); };
  return (
    <div className="le-f">
      <label htmlFor={inputId}>{label}</label>
      {multiline
        ? <textarea id={inputId} value={draft} maxLength={maxLength} disabled={disabled} rows={3} onChange={(e) => setDraft(e.target.value)} onBlur={commit} />
        : <input id={inputId} type="text" value={draft} maxLength={maxLength} placeholder={placeholder} disabled={disabled}
          onChange={(e) => setDraft(e.target.value)} onBlur={commit} onKeyDown={(e) => { if (e.key === "Enter") commit(); }} />}
    </div>
  );
}

/** An on/off switch row. */
export function SwitchField({ label, checked, onChange }: { label: string; checked: boolean; onChange(v: boolean): void }) {
  const id = useId();
  return (
    <div className="le-f le-tog">
      <span id={id}>{label}</span>
      <button type="button" role="switch" aria-checked={checked} aria-labelledby={id} className="le-sw" onClick={() => onChange(!checked)} />
    </div>
  );
}
