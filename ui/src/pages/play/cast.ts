import type { PlayState, SpellEntry } from "../../api/contract";

/**
 * One way to cast a leveled spell: a slot of a level (or a Pact Magic slot), as a ritual with no slot, with no slot
 * through the feature that grants it (`noSlot`: 2024 Pact of the Chain's Find Familiar), or with one of the feature's
 * limited free casts (`freeCast`: a species' lineage spell once per Long Rest, #117).
 */
export type CastChoice =
  | { kind: "slot"; level: number; pact: boolean; left: number }
  | { kind: "ritual" }
  | { kind: "free" }
  | { kind: "freeCast"; poolId: string; left: number };

/** The limited free cast of a spell: its use pool, the uses left and whether slots may cast it too. */
export interface SpellFreeCast { poolId: string; left: number; alsoWithSlots: boolean }

/** The free cast the character has for `spell`, with its pool (the engine names it `free_cast:<source>:<spell>`). */
export function freeCastOf(spell: SpellEntry, play: PlayState): SpellFreeCast | null {
  const fc = (play.freeCasts ?? []).find((f) => f.spell === spell.id);
  if (!fc) return null;
  const poolId = `free_cast:${fc.source}:${fc.spell}`;
  const pool = (play.resources ?? []).find((r) => r.id === poolId);
  return pool ? { poolId, left: pool.current, alsoWithSlots: fc.alsoWithSlots } : null;
}

/**
 * Can Play cast a spell of Aurora's "Other Spells" (no class slots of its own)? Only when its feature lets it: without a
 * slot, or with a limited free cast.
 */
export const otherSpellCastable = (spell: SpellEntry, play: PlayState): boolean =>
  spell.level > 0 && (Boolean(spell.noSlot) || freeCastOf(spell, play) !== null);

/** The slots a spell of `level` can use now: every pool of that level or higher with a slot left (GitHub #14). */
export function slotChoices(level: number, play: Pick<PlayState, "spellSlots" | "pactSlots">): CastChoice[] {
  const normal = play.spellSlots
    .filter((s) => s.level >= level && s.used < s.max)
    .map((s): CastChoice => ({ kind: "slot", level: s.level, pact: false, left: s.max - s.used }));
  const p = play.pactSlots;
  const pact = p && p.level >= level && p.used < p.max ? [{ kind: "slot", level: p.level, pact: true, left: p.max - p.used } as CastChoice] : [];
  return [...normal, ...pact];
}

/**
 * Every way to cast the spell: without a slot when its feature allows, its free cast while a use is left, its slots, then
 * the ritual when it has the ritual tag. A spell of Aurora's "Other Spells" (`other`) belongs to no class: it takes slots
 * only when its free cast says it may, and is never cast as a ritual.
 */
export function castChoices(spell: SpellEntry, play: PlayState, other = false): CastChoice[] {
  const fc = freeCastOf(spell, play);
  const slots = !other || fc?.alsoWithSlots ? slotChoices(spell.level, play) : [];
  return [
    ...(spell.noSlot ? [{ kind: "free" } as CastChoice] : []),
    ...(fc && fc.left > 0 ? [{ kind: "freeCast", poolId: fc.poolId, left: fc.left } as CastChoice] : []),
    ...slots,
    ...(spell.ritual && !other ? [{ kind: "ritual" } as CastChoice] : []),
  ];
}

/**
 * What a tap on Cast spends: a slot of the spell's own level when one is left, else the only way there is; null asks
 * (the menu opens), so a higher slot is never spent without the user choosing it.
 */
export function defaultChoice(spell: SpellEntry, choices: CastChoice[]): CastChoice | null {
  // a feature that casts the spell without a slot spends nothing, so a tap never takes a slot it does not need
  const free = choices.find((c) => c.kind === "free");
  if (free) return free;
  // the feature's own free cast comes before a slot: a tap spends the use the feature gives
  const freeCast = choices.find((c) => c.kind === "freeCast");
  if (freeCast) return freeCast;
  // the ordinary pools come first, so a Pact Magic slot is the default only when no ordinary slot of that level is left
  const own = choices.find((c) => c.kind === "slot" && c.level === spell.level);
  if (own) return own;
  return choices.length === 1 && choices[0]!.kind === "slot" ? choices[0]! : null;
}

export function choiceLabel(c: CastChoice): string {
  if (c.kind === "free") return "Without a slot";
  if (c.kind === "freeCast") return `Free cast (${c.left} left)`;
  if (c.kind === "ritual") return "As a ritual (no slot)";
  return c.pact ? `Pact Magic slot, level ${c.level} (${c.left} left)` : `Level ${c.level} slot (${c.left} left)`;
}
