import { useState } from "react";
import type { ItemSummary } from "../../api/contract";
import { Alert, Button, ComboBox, Dialog } from "../../components";
import { useApi } from "../../state/ApiContext";
import { useCharacter } from "../../state/CharacterContext";
import { useAsync } from "../../state/useAsync";
import { PressMenu } from "../play/rolls/PressMenu";
import { priceText } from "./itemColumns";
import { clampQty, MAX_QTY } from "./QtyBox";

/** Adds (or buys) `quantity` of the menu's item, on a base for a generic magic weapon or armor. */
export type RunAdd = (item: ItemSummary, quantity: number, buy: boolean, baseItemId?: string) => void;

interface QuantityProps { item: ItemSummary; buy: boolean; baseId: string | null; onRun: RunAdd; onClose: () => void }

/** How many to add or buy, and on which base item when the item needs one. */
function QuantityDialog({ item, buy, baseId, onRun, onClose }: QuantityProps) {
  const api = useApi();
  const { snapshot } = useCharacter();
  const characterId = snapshot?.id;
  const bases = useAsync(() => (characterId ? api.listBaseItems({ characterId, itemId: item.id }) : Promise.resolve([] as ItemSummary[])), [api, characterId, item.id]);
  const [text, setText] = useState("1");
  const [picked, setPicked] = useState(baseId ?? "");
  const list = bases.data ?? [];
  const base = list.some((b) => b.id === picked) ? picked : "";
  const ready = !bases.loading && !bases.error && (list.length === 0 || base !== "");
  const verb = buy ? "Buy" : "Add";
  const quantity = clampQty(Number(text));
  const run = () => {
    if (!ready) return;
    onClose();
    onRun(item, quantity, buy, base || undefined);
  };
  return (
    <Dialog title={`${verb} ${item.name}`} onClose={onClose}
      footer={<><Button onClick={onClose}>Cancel</Button><Button variant="primary" disabled={!ready} onClick={run}>{verb}</Button></>}>
      <div className="eq-addform">
        <label>
          <span className="eq-tlabel">Quantity</span>
          <input type="text" inputMode="numeric" autoComplete="off" value={text} maxLength={String(MAX_QTY).length}
            onFocus={(e) => e.currentTarget.select()} onChange={(e) => setText(e.target.value.replace(/\D/g, ""))} onBlur={() => setText(String(quantity))}
            onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); run(); } }} />
        </label>
        {list.length > 0 && (
          <div>
            <span className="eq-tlabel">Base item</span>
            <ComboBox aria-label="Base item" value={base} onChange={setPicked} options={[{ value: "", label: "Choose a base item", disabled: true }, ...list.map((b) => ({ value: b.id, label: b.name }))]} />
          </div>
        )}
        {buy && item.costCp > 0 && <div><span className="eq-tlabel">Price</span><output>{priceText(item.costCp * quantity)}</output></div>}
      </div>
      {bases.error && <Alert tone="danger">{bases.error}</Alert>}
    </Dialog>
  );
}

/**
 * The catalogue row's menu (GitHub #143), opened by a right-click, a long press or the menu key: Add and Buy take one, their
 * Quantity entries ask how many. An item made on a base (a "+1 weapon") asks for the base when none is picked in the list.
 */
export function CatalogMenu({ item, anchor, baseId, onRun }: { item: ItemSummary; anchor: HTMLElement; baseId: string | null; onRun: RunAdd }) {
  const api = useApi();
  const { snapshot } = useCharacter();
  const [open, setOpen] = useState(true);
  const [ask, setAsk] = useState<"add" | "buy" | null>(null);
  const one = async (buy: boolean) => {
    if (!snapshot) return;
    // A list of bases that cannot be read is told in the dialog, which asks for it again.
    const bases = await api.listBaseItems({ characterId: snapshot.id, itemId: item.id }).catch(() => null);
    const base = bases?.find((b) => b.id === baseId);
    if (bases === null || (bases.length > 0 && !base)) setAsk(buy ? "buy" : "add");
    else onRun(item, 1, buy, base?.id);
  };
  if (open) {
    return (
      <PressMenu anchor={anchor} label={item.name} onClose={() => setOpen(false)} items={[
        { label: "Add", run: () => void one(false) },
        { label: "Add Quantity...", run: () => setAsk("add") },
        { label: "Buy", run: () => void one(true), separator: true },
        { label: "Buy Quantity...", run: () => setAsk("buy") },
      ]} />
    );
  }
  return ask && <QuantityDialog item={item} buy={ask === "buy"} baseId={baseId} onRun={onRun} onClose={() => setAsk(null)} />;
}
