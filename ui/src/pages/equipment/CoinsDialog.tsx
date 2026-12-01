import { useState } from "react";
import type { CoinKey } from "../../api/contract";
import { Button, Flyout, IconButton } from "../../components";
import { usePhone } from "../../lib/phone";
import { useCharacter } from "../../state/CharacterContext";

const COINS: { key: CoinKey; label: string }[] = [
  { key: "pp", label: "Platinum" }, { key: "gp", label: "Gold" }, { key: "ep", label: "Electrum" }, { key: "sp", label: "Silver" }, { key: "cp", label: "Copper" },
];

/** Largest count of one coin the host takes (`set_coins`). */
export const MAX_COINS = 1_000_000_000;
/** "1,000,000,000": the longest amount the box takes, with its separators. */
const MAX_TYPED = 13;

/**
 * A typed coin amount (GitHub #82): digits with optional thousands separators ("1,000", "1 000"). Null for an empty or
 * malformed amount; anything above {@link MAX_COINS} is that maximum.
 */
export function parseCoinAmount(text: string): number | null {
  const digits = text.trim().replace(/[,\s\u00a0\u202f]/g, "");
  if (!/^\d+$/.test(digits)) return null;
  return Math.min(MAX_COINS, Number(digits));
}

/** Keep only what an amount can hold while typing: digits and thousands separators. */
const typedAmount = (text: string) => text.replace(/[^\d, \u00a0\u202f]/g, "").slice(0, MAX_TYPED);

/**
 * One coin's count, typed like the classic builder's coin boxes: the amount is set on Enter or when the box loses focus,
 * Escape puts the stored count back, the up and down arrows step by one.
 */
function CoinAmount({ label, value, onSet }: { label: string; value: number; onSet: (n: number) => void }) {
  const [text, setText] = useState<string | null>(null);
  const commit = () => {
    const n = text === null ? null : parseCoinAmount(text);
    setText(null);
    if (n !== null && n !== value) onSet(n);
  };
  return (
    <input
      className="coin-input" inputMode="numeric" autoComplete="off" aria-label={`${label} coins`} value={text ?? String(value)}
      onFocus={(e) => e.currentTarget.select()}
      onChange={(e) => setText(typedAmount(e.target.value))}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") { e.preventDefault(); commit(); }
        else if (e.key === "Escape" && text !== null) { e.stopPropagation(); setText(null); }
        else if (e.key === "ArrowUp" && value < MAX_COINS) { e.preventDefault(); setText(null); onSet(value + 1); }
        else if (e.key === "ArrowDown" && value > 0) { e.preventDefault(); setText(null); onSet(value - 1); }
      }}
    />
  );
}

export function CoinsDialog({ onClose }: { onClose: () => void }) {
  const { snapshot, mutate } = useCharacter();
  // Phones (B-48 WP5): the four buttons show their amount ("10", "1") beside the minus or plus, so "- -" / "+ +" read clearly.
  const phone = usePhone();
  const amount = (n: number) => (phone ? String(n) : undefined);
  if (!snapshot) return null;
  const coins = snapshot.inventory.coins;
  const adjust = (coin: CoinKey, delta: number) => void mutate((api, id) => api.adjustCoins({ characterId: id, coin, delta }));
  const set = (coin: CoinKey, n: number) => void mutate((api, id) => api.setCoins({ characterId: id, coin, amount: n }));
  return (
    <Flyout title="Coin purse" width="coinage" onClose={onClose} footer={<Button variant="flat" onClick={onClose}>Done</Button>}>
      <div className="stack eq-coins-flyout">
        <p role="status"><strong>Total: {snapshot.inventory.totalGp} gp</strong></p>
        {COINS.map((c) => (
          <div key={c.key} className="coin-row">
            <span style={{ width: "6rem" }}>{c.label}</span>
            <IconButton icon="minus" variant="default" label={`Remove 10 ${c.label}`} caption={amount(10)} onClick={() => adjust(c.key, -10)} />
            <IconButton icon="minus" variant="default" label={`Remove 1 ${c.label}`} caption={amount(1)} onClick={() => adjust(c.key, -1)} />
            <CoinAmount label={c.label} value={coins[c.key]} onSet={(n) => set(c.key, n)} />
            <IconButton icon="plus" variant="default" label={`Add 1 ${c.label}`} caption={amount(1)} onClick={() => adjust(c.key, 1)} />
            <IconButton icon="plus" variant="default" label={`Add 10 ${c.label}`} caption={amount(10)} onClick={() => adjust(c.key, 10)} />
          </div>
        ))}
        <hr />
        {/* The classic builder's exchange buttons: everything becomes this coin, the remainder stays in smaller coins. */}
        <div className="row">
          <span className="field-label">Convert everything to</span>
          {COINS.map((c) => (
            <Button key={c.key} small aria-label={`Convert everything to ${c.label.toLowerCase()} (${c.key})`} title={`Exchange everything to ${c.label.toLowerCase()} coins; what is left stays in smaller coins.`}
              onClick={() => void mutate((api, id) => api.convertCoins({ characterId: id, to: c.key }))}>{c.key}</Button>
          ))}
        </div>
      </div>
    </Flyout>
  );
}
