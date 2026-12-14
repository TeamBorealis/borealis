import type { ReactNode } from "react";
import { ArtSlider, CLASSIC_ART_TEXT, ClassicSwitch, DesignPicker, LayoutPicker, type SheetLookState } from "./pickers";

/** The layout editor's hooks into the panel (§11 redesign): the same controls, wired to the editor. */
export interface LookPanelEditor {
  /** The layout being edited (the one in use). */
  layoutId: string | null;
  dirty: boolean;
  /** The ⋯ menu beside the layout picker. */
  menu: ReactNode;
  onLayout(id: string): void;
  onClassic(on: boolean): void;
  onDesign(design: string): void;
}

/**
 * #87 Sheet page (desktop): the app-wide layout with the Classic switch, and this character's design and art amount
 * (§9.2, §9.9, §10, §10.1). Shown only while the hidden switch is on. The layout editor shows the same panel, with its ⋯
 * menu beside the picker and why Auto chose the design as the design picker's tooltip.
 */
export function SheetLookPanel({ look, editor }: { look: SheetLookState; editor?: LookPanelEditor }) {
  const { list, designs, info } = look;
  if (!list) return null;
  const reason = info && (info.choice === "auto" || info.fellBack) ? info.reason : undefined;
  return (
    <div className="v4-sheet-look" aria-label="Layout and design" role="group">
      <div className="v4-sheet-look-row">
        <LayoutPicker list={list} value={editor?.layoutId ?? list.effectiveId} dirty={editor?.dirty} extra={editor?.menu}
          onChange={(id) => (editor ? editor.onLayout(id) : void look.setDefault(id))} label="Layout (all characters)" />
        <ClassicSwitch on={list.classic} onChange={(on) => (editor ? editor.onClassic(on) : void look.setClassic(on))} />
      </div>
      {list.note && <p className="sl-hint v4-sheet-note" role="status">{list.note}</p>}
      <div className="v4-sheet-look-row">
        <DesignPicker designs={designs} value={info?.choice ?? "borealis"} info={info} title={editor ? reason : undefined}
          onChange={(d) => (editor ? editor.onDesign(d) : void look.setDesign(d))} label="Design (this character)" />
        {list.classic
          ? <div className="sl-art"><span className="sl-label">Art amount</span><p className="sl-classic-art">{CLASSIC_ART_TEXT}</p></div>
          : <ArtSlider value={look.art} inkUse={info?.inkUse ?? null} onChange={look.previewArt} onCommit={(v) => void look.commitArt(v)} />}
      </div>
      {!editor && info && info.choice === "auto" && <p className="sl-hint">{info.reason}</p>}
      {!editor && info?.fellBack && info.choice !== "auto" && <p className="sl-hint" role="status">{info.reason}</p>}
      {look.error && <p className="sl-hint err" role="alert">{look.error}</p>}
    </div>
  );
}

/** "This layout leaves out: spells" under the preview (§11.3), or nothing. */
export function LeavesOutLine({ look }: { look: SheetLookState }) {
  const names = look.list?.leavesOut ?? [];
  if (!look.enabled || names.length === 0) return null;
  return <p className="v4-sheet-leaves">This layout leaves out: {names.map((n) => n.toLowerCase()).join(", ")}</p>;
}
