import type { CompanionPlay, CompanionState } from "../../api/types/character";
import { tryParseNotation } from "../../lib/dice";

export const emptyCompanionPlay = (): CompanionPlay => ({damageTaken: 0, temporaryHp: 0, conditions: [], resources: []});
export const playOf = (c: CompanionState): CompanionPlay => c.play ?? emptyCompanionPlay();
export const companionHp = (c: CompanionState): number => Math.max(0, c.hp - playOf(c).damageTaken);

/** Damage uses temporary HP first. No negative HP; extra damage does not create hidden wounds. */
export function companionDamage(c: CompanionState, amount: number): CompanionPlay {
  const p = playOf(c);
  const absorbed = Math.min(amount, p.temporaryHp);
  return {...p, temporaryHp: p.temporaryHp - absorbed,
    damageTaken: Math.min(Math.max(0,c.hp), p.damageTaken + amount - absorbed)};
}
export function companionHeal(c: CompanionState, amount: number): CompanionPlay {
  const p = playOf(c);
  return {...p, damageTaken: Math.max(0, Math.min(p.damageTaken, Math.max(0,c.hp)) - amount)};
}
export function companionRest(p: CompanionPlay, long: boolean): CompanionPlay {
  return {...p, ...(long ? {damageTaken: 0, temporaryHp: 0, concentration: null} : {}),
    resources: p.resources.map(r => r.recovery === "short_rest" || (long && (r.recovery === "long_rest" || r.recovery === "recharge")) ? {...r,used:0} : r)};
}

/** Imported stat block prose does not have a universal attack schema. Only offer rolls for
 * explicit printed modifiers and dice; never guess a missing attack bonus or damage. */
export function companionAttack(text: string) {
  const hit = /([+-]\s*\d+)\s+to hit\b|\battack roll\s*:\s*([+-]\s*\d+)/i.exec(text);
  const damage = /\bhit\s*:\s*(?:\d+\s*\(\s*)?(\d*d\d+(?:\s*[+-]\s*\d+)?)/i.exec(text);
  const modifier = hit ? Number((hit[1] ?? hit[2])!.replace(/\s/g,"")) : null;
  const notation = damage?.[1] ?? null;
  return {modifier: modifier !== null && Number.isSafeInteger(modifier) ? modifier : null,
    expr: notation ? tryParseNotation(notation) : null, notation};
}
