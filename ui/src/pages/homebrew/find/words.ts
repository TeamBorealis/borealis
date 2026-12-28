/**
 * How the creator's search reads words: filler words, word endings, groups of words that mean the same to a player, and
 * classes of names (any skill, any ability...) so a phrase written about one skill also answers for another.
 */

/** Filler words that say nothing about what is wanted. "instead", "without", "again" and "while" do, so they stay. */
const STOP: ReadonlySet<string> = new Set((
  "a an the of to for with in on at is are be been am it its it's this that these those and or but so if then than as by from into "
  + "i im i'm my me mine we our you your he she they them their his her him who which what where when how why do does did doing done can could "
  + "should would will want wants wanted need needs like make makes making made let lets get gets getting got give gives giving gave have has had "
  + "some something thing things stuff just also there here up out about please add adding set put homebrew creator element"
).split(" "));

/** Endings are cut so "crits", "critical hits" and "raging" meet "crit", "critical hit" and "rage". */
export function stem(word: string): string {
  let w = word;
  if (w.length > 4 && w.endsWith("ies")) w = `${w.slice(0, -3)}y`;
  else if (w.length > 5 && w.endsWith("ing")) w = w.slice(0, -3);
  else if (w.length > 4 && w.endsWith("ed")) w = w.slice(0, -2);
  else if (w.length > 4 && /(?:s|x|z|ch|sh)es$/.test(w)) w = w.slice(0, -2);
  else if (w.length > 3 && w.endsWith("s") && !w.endsWith("ss") && !w.endsWith("us")) w = w.slice(0, -1);
  if (w.length > 3 && /([^aeiouls])\1$/.test(w)) w = w.slice(0, -1);
  if (w.length > 3 && w.endsWith("e")) w = w.slice(0, -1);
  return w;
}

/** The words of a text, lower case, without punctuation ("don't" is "dont", "+2" stays "2"). */
export const rawWords = (text: string): string[] => text.toLowerCase().replace(/['’]/g, "").match(/\{\w+\}|[\p{L}\p{N}]+/gu) ?? [];

/** Names of one class stand for each other: `@skill` for any skill. */
const CLASSES: Readonly<Record<string, readonly string[]>> = {
  "@ability": "strength dexterity constitution intelligence wisdom charisma str dex con int wis cha".split(" "),
  "@skill": "acrobatics animal handling arcana athletics deception history insight intimidation investigation medicine nature perception performance persuasion religion sleight stealth survival".split(" "),
  "@mode": "fly flying flight swim swimming climb climbing burrow burrowing".split(" "),
  "@damage": "acid bludgeoning cold fire force lightning necrotic piercing poison psychic radiant slashing thunder".split(" "),
  "@condition": "blinded charmed deafened frightened grappled incapacitated invisible paralyzed petrified poisoned prone restrained stunned exhausted scared fear feared blind stun paralysis".split(" "),
  "@class": "barbarian bard cleric druid fighter monk paladin ranger rogue sorcerer warlock wizard".split(" "),
};

/** The placeholder a phrase uses for any member of a class. */
const PLACEHOLDERS: Readonly<Record<string, string>> = { "{ability}": "@ability", "{skill}": "@skill", "{mode}": "@mode" };

const CLASS_OF: ReadonlyMap<string, string> = new Map(Object.entries(CLASSES).flatMap(([c, names]) => names.map((n) => [stem(n), c] as const)));

/** The class a word (as stemmed) belongs to. */
export const classOf = (token: string): string | undefined => CLASS_OF.get(token);

/** Words that mean the same to a player; each stands for the others in a search. */
const GROUPS: readonly (readonly string[])[] = [
  ["ability", "stat", "attribute", "score"], ["modifier", "mod"], ["damage", "dmg"], ["hp", "health", "hitpoints"], ["ac", "armour", "armor", "defense", "defence"],
  ["proficiency", "prof", "proficient"], ["bonus", "extra", "plus", "increase", "boost", "raise", "buff", "additional", "higher"], ["advantage", "adv"], ["disadvantage", "disadv"],
  ["critical", "crit"], ["save", "saving"], ["dc", "difficulty"], ["swap", "replace", "change", "switch", "exchange", "trade"], ["resistance", "resist"], ["immunity", "immune"],
  ["spell", "magic"], ["cast", "caster", "casting", "spellcasting"], ["monster", "creature", "beast", "enemy", "npc"], ["race", "species", "ancestry"], ["subclass", "archetype"],
  ["prerequisite", "requirement", "require", "prereq"], ["uses", "charges", "times"], ["recharge", "recover", "regain", "refresh", "restore"], ["heal", "healing", "cure"],
  ["speed", "movement", "faster", "move"], ["darkvision", "nightvision"], ["pick", "choose", "select", "choice", "option"], ["weapon", "sword"], ["description", "text"],
  ["double", "twice"], ["teleport", "blink"], ["gear", "equipment"], ["str", "strength"], ["dex", "dexterity"], ["con", "constitution"], ["int", "intelligence"],
  ["wis", "wisdom"], ["cha", "charisma"], ["asi", "improvement"], ["share", "export"], ["reroll", "roll"], ["fly", "flight", "wing"], ["different", "another", "other", "instead"],
];

const SAME: ReadonlyMap<string, readonly string[]> = (() => {
  const m = new Map<string, readonly string[]>();
  for (const g of GROUPS) {
    const stems = [...new Set(g.map(stem))];
    for (const s of stems) m.set(s, [...new Set([...(m.get(s) ?? []), ...stems.filter((x) => x !== s)])]);
  }
  return m;
})();

/** Words that mean the same as `token`. */
export const sameAs = (token: string): readonly string[] => SAME.get(token) ?? [];

/** A text's words without filler. A text of filler only keeps its words, so "get" still finds something. */
export function saidWords(text: string): string[] {
  const words = rawWords(text);
  const kept = words.filter((w) => !STOP.has(w));
  return kept.length > 0 ? kept : words;
}

/** A text's search tokens: the stems of its words without filler. */
export const tokensOf = (text: string): string[] => saidWords(text).map((w) => PLACEHOLDERS[w] ?? stem(w));

/** Two words that differ by at most `limit` typing slips (a missing, extra, wrong or swapped letter); the slips, else null. */
export function slips(a: string, b: string, limit: number): number | null {
  if (Math.abs(a.length - b.length) > limit) return null;
  let before: number[] = [];
  let row = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i += 1) {
    const next = [i];
    for (let j = 1; j <= b.length; j += 1) {
      let v = Math.min(row[j]! + 1, next[j - 1]! + 1, row[j - 1]! + (a[i - 1] === b[j - 1] ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) v = Math.min(v, before[j - 2]! + 1);
      next.push(v);
    }
    before = row;
    row = next;
  }
  const d = row[b.length]!;
  return d <= limit ? d : null;
}
