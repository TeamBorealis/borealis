import { ArtSlider, CLASSIC_ART_TEXT, ClassicSwitch, DesignPicker, LayoutPicker, type SheetLookState } from "./pickers";

/**
 * #87 Sheet page (desktop): the app-wide layout with the Classic switch, and this character's design and art amount
 * (§9.2, §9.9, §10, §10.1). Shown only while the hidden switch is on.
 */
export function SheetLookPanel({ look }: { look: SheetLookState }) {
  const { list, designs, info } = look;
  if (!list) return null;
  return (
    <div className="v4-sheet-look" aria-label="Layout and design" role="group">
      <div className="v4-sheet-look-row">
        <LayoutPicker list={list} value={list.effectiveId} onChange={(id) => void look.setDefault(id)} label="Layout (all characters)" />
        <ClassicSwitch on={list.classic} onChange={(on) => void look.setClassic(on)} />
      </div>
      {list.note && <p className="sl-hint v4-sheet-note" role="status">{list.note}</p>}
      <div className="v4-sheet-look-row">
        <DesignPicker designs={designs} value={info?.choice ?? "borealis"} info={info} onChange={(d) => void look.setDesign(d)} label="Design (this character)" />
        {list.classic
          ? <div className="sl-art"><span className="sl-label">Art amount</span><p className="sl-classic-art">{CLASSIC_ART_TEXT}</p></div>
          : <ArtSlider value={look.art} inkUse={info?.inkUse ?? null} onChange={look.previewArt} onCommit={(v) => void look.commitArt(v)} />}
      </div>
      {info && info.choice === "auto" && <p className="sl-hint">{info.reason}</p>}
      {info?.fellBack && info.choice !== "auto" && <p className="sl-hint" role="status">{info.reason}</p>}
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
