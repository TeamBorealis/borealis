import { type KeyboardEvent, useId, useRef, useState } from "react";
import { Button, ComboBox, Modal, ToggleSwitch, useToast } from "../../components";
import { ArtSlider, CLASSIC_ART_TEXT, LayoutThumb, Swatch, type SheetLookState } from "./pickers";
import { LAYOUT_FILE_ACCEPT } from "./pickers/layoutFiles";
import { useLayoutImport } from "./pickers/useLayoutImport";
import { useLayoutShare } from "./pickers/useLayoutShare";
import type { DesignSummary } from "../../api/types/sheetLayout";

export const LAYOUT_SCREEN_TITLE = "Layout & design";
export const SHARE_LAYOUT_LABEL = "Share layout";
export const PHONE_LAYOUT_NOTE = "Create and edit layouts on a computer. Layouts you make there arrive here with Send to device.";

/** The design choices as select options: Auto with what it picks, the general design, classes, then "Class · Expansion". */
export function designOptions(designs: DesignSummary[], autoLabel: string | null): { value: string; label: string }[] {
  const byId = new Map(designs.map((d) => [d.id, d]));
  return [
    { value: "auto", label: autoLabel ? `Auto: ${autoLabel}` : "Auto (highest class)" },
    ...designs.filter((d) => d.kind === "general").map((d) => ({ value: "borealis", label: `${d.name} (general)` })),
    ...designs.filter((d) => d.kind === "class").map((d) => ({ value: d.id, label: d.name })),
    ...designs.filter((d) => d.kind === "expansion").map((d) => ({ value: d.id, label: `${byId.get(d.classId ?? "")?.name ?? ""} · ${d.name}` })),
  ];
}

const RADIO_STEP: Record<string, number> = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };

/** A radio group's keys (ARIA radio pattern, §15): one tab stop; arrows move to the next or previous radio and pick it. */
export function radioKey(e: KeyboardEvent<HTMLElement>, pick: (value: string) => void): void {
  const step = RADIO_STEP[e.key];
  if (!step) return;
  const radios = [...e.currentTarget.querySelectorAll<HTMLElement>("[role=radio]")];
  const at = radios.indexOf(document.activeElement as HTMLElement);
  const next = radios[(at + step + radios.length) % radios.length];
  if (!next) return;
  e.preventDefault();
  next.focus();
  pick(next.dataset.value ?? "");
}

export interface LayoutDesignScreenProps {
  look: SheetLookState;
  characterId: string | null;
  characterName: string;
  onClose: () => void;
}

/**
 * Phones and tablets (§12): the character's design and art amount, the Classic switch and the app-wide layout. Layouts are
 * picked, imported and shared here (Share layout: user, 2026-12-13), never edited (S9).
 */
export function LayoutDesignScreen({ look, characterId, characterName, onClose }: LayoutDesignScreenProps) {
  const toast = useToast();
  const designId = useId();
  const file = useRef<HTMLInputElement>(null);
  const { list, designs, info } = look;
  const [pick, setPick] = useState<string | null>(null);
  const chosen = pick ?? list?.effectiveId ?? null;
  const shared = useLayoutShare(chosen, characterId);
  const { start, dialogs } = useLayoutImport((r) => { setPick(r.layout.id); void look.refresh(); });
  const autoLabel = info && info.choice === "auto" ? info.design.label : null;
  const use = async () => {
    if (!chosen || !list || chosen === list.effectiveId) return;
    await look.setDefault(chosen);
    toast.push(`Every character's sheet now uses "${list.layouts.find((l) => l.id === chosen)?.name ?? chosen}".`);
  };
  const footer = <Button onClick={onClose}>Close</Button>;
  return (
    <Modal title={LAYOUT_SCREEN_TITLE} onClose={onClose} full className="sl-phone" footer={footer}>
      <section aria-labelledby={`${designId}-h`}>
        <h3 className="sl-phone-sec" id={`${designId}-h`}>Design for {characterName}</h3>
        <div className="sl-phone-design">
          <Swatch accent={info?.design.accent ?? null} />
          <ComboBox id={designId} aria-label={`Design for ${characterName}`} value={info?.choice ?? "borealis"} options={designOptions(designs, autoLabel)} onChange={(v) => void look.setDesign(v)} />
        </div>
        {info && <p className="sl-hint">{info.reason}.</p>}
        <p className="sl-hint">Characters made before Borealis 1.6 keep the general Borealis design until you change it.</p>
      </section>
      <section aria-labelledby={`${designId}-art`}>
        <h3 className="sl-phone-sec" id={`${designId}-art`}>Art amount</h3>
        {list?.classic
          ? <p className="sl-classic-art">{CLASSIC_ART_TEXT}</p>
          : <ArtSlider value={look.art} inkUse={info?.inkUse ?? null} onChange={look.previewArt} onCommit={(v) => void look.commitArt(v)} label="Art amount" hideLabel />}
      </section>
      <div className="sl-phone-row">
        <span>Classic sheet (all characters)</span>
        <ToggleSwitch checked={list?.classic ?? false} onChange={(on) => void look.setClassic(on)} label="Classic sheet (all characters)" />
      </div>
      <section aria-labelledby={`${designId}-lay`}>
        <h3 className="sl-phone-sec" id={`${designId}-lay`}>Layout for all characters</h3>
        {list?.note && <p className="sl-hint" role="status">{list.note}</p>}
        <div role="radiogroup" aria-label="Layouts" className="sl-phone-cards" onKeyDown={(e) => radioKey(e, setPick)}>
          {list?.layouts.map((l, i) => (
            <button key={l.id} type="button" role="radio" aria-checked={l.id === chosen} className="sl-phone-card" data-value={l.id}
              tabIndex={l.id === chosen || (!chosen && i === 0) ? 0 : -1} onClick={() => setPick(l.id)}>
              <LayoutThumb pages={l.thumbnail} width={44} />
              <span className="sl-pop-text">
                <b>{l.name}{l.id === list.effectiveId ? <span className="sl-badge">In use</span> : null}</b>
                <small>{l.description || (l.builtin ? "Built-in" : "My layout")}</small>
                <small>{l.thumbnail.length} designed {l.thumbnail.length === 1 ? "page" : "pages"}</small>
              </span>
            </button>
          ))}
        </div>
        <div className="sl-phone-btns">
          <Button variant="primary" onClick={() => void use()} disabled={!chosen || chosen === list?.effectiveId}>Use this layout</Button>
          <Button onClick={() => file.current?.click()}>Import layout file</Button>
          <Button onClick={shared.share} disabled={!shared.ready}>{SHARE_LAYOUT_LABEL}</Button>
          <input ref={file} type="file" accept={LAYOUT_FILE_ACCEPT} hidden aria-hidden="true" tabIndex={-1}
            onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) void start(f); }} />
        </div>
        <p className="sl-hint" role="status">{shared.note && !shared.note.error ? shared.note.text : ""}</p>
        {shared.note?.error && <p className="sl-hint err" role="alert">{shared.note.text}</p>}
        <p className="sl-hint">{PHONE_LAYOUT_NOTE}</p>
      </section>
      {look.error && <p className="sl-hint err" role="alert">{look.error}</p>}
      {dialogs}
    </Modal>
  );
}
