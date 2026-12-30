/**
 * The ⋯ menu's small dialogs (§11 redesign): Layout settings (name, description, rules, text sizes), Page settings (what
 * the page holds, when it prints, reading order) and Keyboard shortcuts. Every change applies at once and is one undo step.
 */
import type { LayoutCatalogue, LayoutEdition, PageRole, PrintRule, SheetLayout } from "../../../api/contract";
import { Button, Modal } from "../../../components";
import { RangeField, SelectField, TextField } from "./fields";
import { readingOrder } from "./geometry";
import { minRange } from "./inspectorState";
import { blockName } from "./layoutOps";

const ROLES: { value: PageRole; label: string }[] = [
  { value: "core", label: "Core" }, { value: "features", label: "Features" }, { value: "spells", label: "Spells" },
  { value: "inventory", label: "Inventory" }, { value: "story", label: "Story" }, { value: "other", label: "Other" },
];

const closeFooter = (onClose: () => void) => <Button variant="primary" onClick={onClose}>Close</Button>;

export interface LayoutSettingsProps {
  layout: SheetLayout;
  cat: LayoutCatalogue | null;
  onLayout(patch: Partial<SheetLayout>): void;
  onClose(): void;
}

export function LayoutSettingsDialog({ layout, cat, onLayout, onClose }: LayoutSettingsProps) {
  const baseRange = cat?.grid.baseRange ?? [6, 10];
  const smallest = minRange(cat);
  return (
    <Modal title="Layout settings" onClose={onClose} footer={closeFooter(onClose)}>
      <div className="le-dlg">
        <TextField id="le-lname" label="Name" value={layout.name} maxLength={80} onCommit={(v) => onLayout({ name: v.trim() || layout.name })} />
        <TextField id="le-ldesc" label="Description" value={layout.description ?? ""} maxLength={1000} multiline onCommit={(v) => onLayout({ description: v })} />
        <SelectField id="le-ledition" label="Rules" value={layout.edition}
          options={[{ value: "any", label: "Both editions" }, { value: "2014", label: "2014 characters only" }, { value: "2024", label: "2024 characters only" }]}
          onChange={(v) => onLayout({ edition: v as LayoutEdition })} />
        <RangeField id="le-lbase" label="Base text size" value={layout.text.base} range={baseRange} onCommit={(v) => onLayout({ text: { ...layout.text, base: v } })} />
        <RangeField id="le-lmin" label="Smallest text allowed" value={layout.text.min} range={smallest} onCommit={(v) => onLayout({ text: { ...layout.text, min: v } })} />
      </div>
    </Modal>
  );
}

export interface PageSettingsProps {
  layout: SheetLayout;
  page: number;
  /** The page's printed number, when it prints. */
  number: number | null;
  cat: LayoutCatalogue | null;
  onPage(patch: { role?: PageRole; print?: PrintRule }): void;
  onOrder(id: string, delta: number): void;
  onResetOrder(): void;
  onClose(): void;
}

export function PageSettingsDialog(p: PageSettingsProps) {
  const pg = p.layout.pages[p.page];
  if (!pg) return null;
  const order = readingOrder(pg.blocks, pg.order);
  const title = p.number !== null ? `Page ${p.number} settings` : `Layout page ${p.page + 1} settings`;
  return (
    <Modal title={title} onClose={p.onClose} footer={closeFooter(p.onClose)}>
      <div className="le-dlg">
        <SelectField id="le-role" label="Page holds" value={pg.role} options={ROLES} onChange={(v) => p.onPage({ role: v as PageRole })} />
        <SelectField id="le-print" label="Print this page" value={pg.print}
          options={[{ value: "always", label: "Always" }, { value: "has-content", label: "Only when it has content" }]}
          onChange={(v) => p.onPage({ print: v as PrintRule })} />
        <div className="le-f">
          <span className="le-fl" id="le-order-l">Reading order</span>
          <ol className="le-order" aria-labelledby="le-order-l">
            {order.map((b, i) => {
              const name = blockName(p.cat, b);
              return (
                <li key={b.id}>
                  <span>{name}</span>
                  <button type="button" className="le-mini" aria-label={`Move ${name} earlier`} disabled={i === 0} onClick={() => p.onOrder(b.id, -1)}>↑</button>
                  <button type="button" className="le-mini" aria-label={`Move ${name} later`} disabled={i === order.length - 1} onClick={() => p.onOrder(b.id, 1)}>↓</button>
                </li>
              );
            })}
          </ol>
          <div className="le-help">Screen readers and the keyboard follow this order.{pg.order ? " " : ""}
            {pg.order && <button type="button" className="le-link" onClick={p.onResetOrder}>Use top-to-bottom order</button>}
          </div>
        </div>
      </div>
    </Modal>
  );
}

/** The shortcuts (§11.2, §15), with the platform's modifier. */
export function shortcutRows(mac: boolean): [string, string][] {
  const mod = mac ? "⌘" : "Ctrl";
  return [
    ["Tab", "Go to the next block"],
    ["Arrows", "Move the block one cell"],
    ["Shift + arrows", "Resize the block"],
    ["Alt + arrows", "Swap with the neighbouring block"],
    ["Enter", "Open the block's bar"],
    ["Delete", "Remove the block"],
    ["Esc", "Close the bar, or cancel a drag"],
    [`${mod} + Z`, "Undo"],
    [`${mod} + Shift + Z`, "Redo"],
    [`${mod} + + / − / 0`, "Zoom in, out, fit the page"],
    [`${mod} + Shift + S`, "Save as"],
    ["?", "These shortcuts"],
  ];
}

export function ShortcutsDialog({ mac, onClose }: { mac: boolean; onClose(): void }) {
  return (
    <Modal title="Keyboard shortcuts" onClose={onClose} footer={closeFooter(onClose)}>
      <table className="le-keys">
        <tbody>
          {shortcutRows(mac).map(([k, what]) => <tr key={k}><th scope="row"><kbd>{k}</kbd></th><td>{what}</td></tr>)}
        </tbody>
      </table>
    </Modal>
  );
}
