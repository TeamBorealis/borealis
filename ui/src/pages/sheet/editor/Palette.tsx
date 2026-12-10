import type { PointerEvent, RefObject } from "react";
import type { BlockGroupId, BlockKindInfo, LayoutCatalogue, SheetLayout } from "../../../api/contract";
import { covered, placedKinds } from "./layoutOps";

export const GROUP_NAMES: Record<BlockGroupId, string> = {
  core: "Core",
  combat: "Combat & features",
  spells: "Spells",
  gear: "Gear",
  story: "Story",
};

const GLYPHS: Record<string, string> = {
  header: "Hd", abilities: "Ab", saves: "Sv", skills: "Sk", passives: "Ps", stats: "St", vitals: "HP", attacks: "At",
  features: "Ft", uses: "Us", senses: "Se", proficiencies: "Pr", conditions: "Co", slots: "Sl", spells: "Sp", equipment: "Eq",
  attunement: "Att", coins: "$", portrait: "Po", appearance: "Ap", personality: "Pe", story: "Tx", notes: "No", companion: "Cm",
};

export function glyphOf(kind: BlockKindInfo): string {
  return GLYPHS[kind.id] ?? kind.name.slice(0, 2);
}

/** The palette mark of a kind (§11.1): "placed" for a single-use kind on the sheet, "not on sheet" for missing core content. */
export function paletteMark(layout: SheetLayout | null, kind: BlockKindInfo): "placed" | "missing" | null {
  if (!layout) return null;
  if (!kind.repeat && placedKinds(layout).has(kind.id)) return "placed";
  if (kind.core && !covered(layout, kind.id)) return "missing";
  return null;
}

/** Palette groups in catalogue order. */
export function paletteGroups(cat: LayoutCatalogue | null): { group: BlockGroupId; kinds: BlockKindInfo[] }[] {
  const out: { group: BlockGroupId; kinds: BlockKindInfo[] }[] = [];
  for (const k of cat?.kinds ?? []) {
    const g = out.find((x) => x.group === k.group);
    if (g) g.kinds.push(k);
    else out.push({ group: k.group, kinds: [k] });
  }
  return out;
}

export interface PaletteProps {
  cat: LayoutCatalogue | null;
  layout: SheetLayout | null;
  paletteRef: RefObject<HTMLElement>;
  /** "Drop here to remove <name>" while a block is dragged over the palette. */
  deleteHint: string | null;
  disabled: boolean;
  onAdd(kind: string): void;
  onDragStart(e: PointerEvent<HTMLButtonElement>, kind: string): void;
}

/** The block list (§11.1): every kind, grouped, with its comfortable size; also the drop target that removes a block. */
export function Palette(p: PaletteProps) {
  return (
    <nav ref={p.paletteRef} className={`le-pal${p.deleteHint ? " drop-del" : ""}`} aria-label="Blocks">
      {p.deleteHint && <div className="le-pal-del" role="status">{`Drop here to remove ${p.deleteHint}`}</div>}
      <h2>Blocks</h2>
      <p className="lead">Drag a block onto the page, or press Enter to add it to the first free space.</p>
      {paletteGroups(p.cat).map(({ group, kinds }) => (
        <div key={group} role="group" aria-label={GROUP_NAMES[group]}>
          <h3>{GROUP_NAMES[group]}</h3>
          {kinds.map((k) => {
            const a = k.arrangements[0];
            const mark = paletteMark(p.layout, k);
            const size = a ? `${a.w}×${a.h}` : "";
            return (
              <button
                key={k.id}
                type="button"
                className="le-pi"
                data-kind={k.id}
                disabled={p.disabled}
                title={`${k.name}: comfortable size ${a?.w ?? 2} × ${a?.h ?? 2} cells (can be smaller)`}
                aria-label={`Add ${k.name}${mark === "placed" ? ", placed" : mark === "missing" ? ", not on sheet" : ""}, ${a?.w ?? 2} by ${a?.h ?? 2} cells`}
                onPointerDown={(e) => p.onDragStart(e, k.id)}
                onClick={(e) => { if (e.detail === 0) p.onAdd(k.id); }}
              >
                <span className="gl" aria-hidden="true">{glyphOf(k)}</span>
                <span className="nm">{k.name}
                  {mark === "placed" && <span className="used">placed</span>}
                  {mark === "missing" && <span className="miss">not on sheet</span>}
                </span>
                <span className="mn" aria-hidden="true">{size}</span>
              </button>
            );
          })}
        </div>
      ))}
    </nav>
  );
}
