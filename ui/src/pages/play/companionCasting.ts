import type { CompanionCast, CompanionFeature, CompanionPlay, CompanionSpell } from "../../api/types/character";
import { slotChoices, choiceLabel } from "./cast";

export function traitCost(feature: CompanionFeature) {
  const effect = feature.effects?.find(e => e.kind === "resource_cost");
  if (!effect) return null;
  return { resourceId: String(effect.resourceId ?? ""), cost: Number(effect.cost) };
}

export function canSpend(p: CompanionPlay, id: string, cost: number): boolean {
  const pool = p.resources.find(r => r.id === id);
  return !!pool && Number.isInteger(cost) && cost > 0 && pool.maximum - pool.used >= cost;
}

export interface CompanionCastChoice extends CompanionCast { label: string; cost: number }

export function companionCastChoices(spell: CompanionSpell, p: CompanionPlay): CompanionCastChoice[] {
  const choices: CompanionCastChoice[] = [];
  if (spell.atWill) choices.push({ spellId: spell.id, castLevel: spell.level, cost: 0, label: "At will" });
  if (spell.usesSlots && spell.level > 0) {
    const slots = p.resources.filter(r => r.slotLevel !== undefined);
    for (const choice of slotChoices(spell.level, {spellSlots: slots.map(r => ({level:r.slotLevel!,max:r.maximum,used:r.used})),pactSlots:null})) {
      if (choice.kind !== "slot") continue;
      const pool = slots.find(r => r.slotLevel === choice.level)!;
      choices.push({spellId:spell.id,resourceId:pool.id,castLevel:choice.level,cost:1,label:choiceLabel(choice)});
    }
  }
  for (const payment of spell.payments) {
    const pool = p.resources.find(r => r.id === payment.resourceId);
    if (!pool || pool.slotLevel !== undefined || !canSpend(p, pool.id, payment.cost) || payment.castLevel < spell.level || payment.castLevel > 9) continue;
    choices.push({spellId:spell.id,resourceId:pool.id,castLevel:payment.castLevel,cost:payment.cost,
      label:`${pool.name} (cost ${payment.cost}, level ${payment.castLevel}, ${pool.maximum-pool.used} left)`});
  }
  return choices;
}

export function spendCompanionResource(p: CompanionPlay, id: string, cost: number): CompanionPlay {
  if (!canSpend(p,id,cost)) throw new Error("Not enough companion resources.");
  return {...p,resources:p.resources.map(r=>r.id===id?{...r,used:r.used+cost}:r)};
}

export function castCompanionSpell(p: CompanionPlay, cast: CompanionCast): CompanionPlay {
  const spell=p.spells?.find(s=>s.id===cast.spellId);
  const choice=spell && companionCastChoices(spell,p).find(c=>c.resourceId===cast.resourceId && c.castLevel===cast.castLevel);
  if (!spell || !choice) throw new Error("Invalid or unavailable companion casting method.");
  const next=choice.resourceId?spendCompanionResource(p,choice.resourceId,choice.cost):p;
  return spell.concentration?{...next,concentration:spell.id}:next;
}
