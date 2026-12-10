import type { DesignInfo, InkUse, LayoutCatalogue, LayoutEdition, PageRole, PrintRule, SheetLayout } from "../../../api/contract";
import { ArtSlider, CLASSIC_ART_TEXT } from "../pickers";
import { designLabel } from "./announce";
import { RangeField, SelectField, TextField } from "./fields";
import { readingOrder } from "./geometry";
import { kindName } from "./layoutOps";

const ROLES: { value: PageRole; label: string }[] = [
  { value: "core", label: "Core" }, { value: "features", label: "Features" }, { value: "spells", label: "Spells" },
  { value: "inventory", label: "Inventory" }, { value: "story", label: "Story" }, { value: "other", label: "Other" },
];

export interface PageInspectorProps {
  layout: SheetLayout;
  page: number;
  cat: LayoutCatalogue | null;
  info: DesignInfo | null;
  classic: boolean;
  art: number;
  inkUse: InkUse | null;
  onArt(v: number): void;
  onArtCommit(v: number): void;
  onPage(patch: { role?: PageRole; print?: PrintRule }): void;
  onOrder(id: string, delta: number): void;
  onResetOrder(): void;
  onDuplicate(): void;
  onRemovePage(): void;
  onMovePage(delta: number): void;
  onLayout(patch: Partial<SheetLayout>): void;
}

/** The inspector with nothing selected (§11.1): the design, the page settings and the layout settings. */
export function PageInspector(p: PageInspectorProps) {
  const pg = p.layout.pages[p.page];
  if (!pg) return null;
  const order = readingOrder(pg.blocks, pg.order);
  const baseRange = p.cat?.grid.baseRange ?? [6, 10];
  const minRange = p.cat?.grid.minRange ?? [5.5, 8];
  return (
    <>
      <section aria-label="Design">
        <h2>Design</h2>
        {p.info && (
          <div className="le-fitinfo" style={{ borderInlineStartColor: p.info.design.accent }}>
            <b>{designLabel(p.info)}</b>
            {p.info.choice === "auto" ? ` (Auto). ${p.info.reason}` : p.info.fellBack ? `. ${p.info.reason}` : ". Chosen for this character; Auto would follow the highest class."}
            <br /><span className="le-muted">The design and art amount follow the character. The layout is one app-wide default.</span>
            {p.classic && <><br /><span className="le-warn-text">Classic sheet: pure black on white. The design and the art amount do not apply.</span></>}
          </div>
        )}
        {p.classic
          ? <p className="le-f le-muted">{CLASSIC_ART_TEXT}</p>
          : <div className="le-f"><ArtSlider id="le-art-panel" label="Art amount (this character)" value={p.art} inkUse={p.inkUse} showPdfKb onChange={p.onArt} onCommit={p.onArtCommit} /></div>}
      </section>
      <hr />
      <section aria-label={`Page ${p.page + 1} settings`}>
        <h2>Page {p.page + 1}</h2>
        <p className="lead">Select a block to change it. With nothing selected, these are the page and layout settings.</p>
        <SelectField id="le-role" label="Page holds" value={pg.role} options={ROLES} onChange={(v) => p.onPage({ role: v as PageRole })} help="Used by the pages to print and the page strip." />
        <SelectField id="le-print" label="Print this page" value={pg.print}
          options={[{ value: "always", label: "Always" }, { value: "has-content", label: "Only when it has content" }]}
          onChange={(v) => p.onPage({ print: v as PrintRule })} />
        <div className="le-f">
          <span className="le-fl" id="le-order-l">Reading order</span>
          <ol className="le-order" aria-labelledby="le-order-l">
            {order.map((b, i) => (
              <li key={b.id}>
                <span>{kindName(p.cat, b.kind)}</span>
                <button type="button" className="le-mini" aria-label={`Move ${kindName(p.cat, b.kind)} earlier`} disabled={i === 0} onClick={() => p.onOrder(b.id, -1)}>↑</button>
                <button type="button" className="le-mini" aria-label={`Move ${kindName(p.cat, b.kind)} later`} disabled={i === order.length - 1} onClick={() => p.onOrder(b.id, 1)}>↓</button>
              </li>
            ))}
          </ol>
          <div className="le-help">Screen readers and the keyboard follow this order.{pg.order ? " " : ""}
            {pg.order && <button type="button" className="le-link" onClick={p.onResetOrder}>Use top-to-bottom order</button>}
          </div>
        </div>
        <div className="le-acts">
          <button type="button" className="le-btn" onClick={p.onDuplicate}>Duplicate page</button>
          <button type="button" className="le-btn" onClick={p.onRemovePage} disabled={p.layout.pages.length < 2}>Remove page</button>
          <button type="button" className="le-btn" onClick={() => p.onMovePage(-1)} disabled={p.page === 0}>Move earlier</button>
          <button type="button" className="le-btn" onClick={() => p.onMovePage(1)} disabled={p.page >= p.layout.pages.length - 1}>Move later</button>
        </div>
      </section>
      <hr />
      <section aria-label="Layout settings">
        <h2>Layout</h2>
        <TextField id="le-lname" label="Name" value={p.layout.name} maxLength={80} onCommit={(v) => p.onLayout({ name: v.trim() || p.layout.name })} />
        <TextField id="le-ldesc" label="Description" value={p.layout.description ?? ""} maxLength={1000} multiline onCommit={(v) => p.onLayout({ description: v })} />
        <SelectField id="le-ledition" label="Rules" value={p.layout.edition}
          options={[{ value: "any", label: "Both editions" }, { value: "2014", label: "2014 characters only" }, { value: "2024", label: "2024 characters only" }]}
          onChange={(v) => p.onLayout({ edition: v as LayoutEdition })} />
        <RangeField id="le-lbase" label="Base text size" value={p.layout.text.base} range={baseRange} onCommit={(v) => p.onLayout({ text: { ...p.layout.text, base: v } })} />
        <RangeField id="le-lmin" label="Smallest text allowed" value={p.layout.text.min} range={minRange} onCommit={(v) => p.onLayout({ text: { ...p.layout.text, min: v } })} />
        <div className="le-kbd">
          Keyboard: <kbd>Tab</kbd> to a block, arrows move it, <kbd>Shift</kbd>+arrows resize, <kbd>Alt</kbd>+arrows swap with the
          neighbour, <kbd>Enter</kbd> options, <kbd>Del</kbd> remove, <kbd>Ctrl</kbd>+<kbd>Z</kbd> undo.
        </div>
      </section>
    </>
  );
}
