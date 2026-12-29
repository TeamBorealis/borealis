import type { HomebrewBlockSpec, HomebrewFieldSpec, HomebrewKindDescriptor, HomebrewStatEntry, HomebrewStatGroup, Ruleset } from "../../../api/contract";
import { type HowTo, HOW_TO } from "./howto";
import type { SearchDoc } from "./rank";
import { classOf, rawWords, stem } from "./words";

/**
 * Every place the creator's search can take someone to, read from the creator's own catalogs (kinds and their fields,
 * rule kinds, statistics), so the list follows them. The words players use for each place are in `phrases.json`;
 * `finder-places.test.ts` fails when a place has none.
 */
export type PlaceGroup = "kind" | "field" | "rule" | "stat" | "how" | "action";

/** A creator page, button or switch the search can open. */
export type ActionId =
  | "spellLists" | "tryIt" | "dataView" | "expert" | "duplicate" | "copyExisting" | "template" | "override" | "keys" | "exportPack" | "importPack" | "sendToDevice"
  | "newPack" | "problems";

export interface Place {
  id: string;
  group: PlaceGroup;
  title: string;
  /** Where it is, from the element down to the thing itself, without the element ("Rules", "Attacks & damage"). */
  trail: readonly string[];
  /** The kinds that have the field, or the kind itself. */
  kinds: readonly string[];
  /** The field key, rule kind or action. */
  key: string;
  /** A "how do I" answer: the rule it opens and what is left to do. */
  how?: HowTo;
  /** A rule that only works inside a state ("While on"). */
  effectOnly?: boolean;
  /** A rule's required choices the typed words can fill in (Stealth, frightened, fly). */
  picks?: readonly HomebrewFieldSpec[];
  /** A statistic's group in the catalog. */
  statGroup?: string;
  /** A statistic: its members by the word that names each ("stealth" -> "stealth:misc"); one member "" when it has no family. */
  stats?: ReadonlyMap<string, HomebrewStatEntry>;
  body: string;
}

const ACTIONS: readonly { id: ActionId; title: string; trail: readonly string[]; body: string }[] = [
  { id: "spellLists", title: "Spell Lists", trail: ["Categories"], body: "Tick which spells are on a class's list, or a subclass's added spells." },
  { id: "tryIt", title: "Try it", trail: ["Element commands"], body: "Test the open element on a character without saving." },
  { id: "dataView", title: "Data", trail: ["Element tabs"], body: "The generated data of the element, read only." },
  { id: "expert", title: "Expert fields", trail: ["Element commands"], body: "Shows the advanced fields." },
  { id: "duplicate", title: "Duplicate", trail: ["Element commands"], body: "A copy of the open element." },
  { id: "copyExisting", title: "New from copy", trail: ["New element", "Start from"], body: "Start from a copy of any loaded element." },
  { id: "template", title: "Start from a template", trail: ["New element", "Start from"], body: "A copy of an SRD element." },
  { id: "override", title: "Override the original", trail: ["New element", "Start from"], body: "Change a loaded element in place." },
  { id: "keys", title: "Keyboard shortcuts", trail: ["Keys"], body: "The creator's keys." },
  { id: "exportPack", title: "Export pack", trail: ["All packs"], body: "Save the pack to a file to share it." },
  { id: "importPack", title: "Import pack", trail: ["All packs"], body: "Open a pack file." },
  { id: "sendToDevice", title: "Send to device", trail: ["All packs"], body: "Send homebrew to another phone or computer." },
  { id: "newPack", title: "New pack", trail: ["All packs"], body: "A new homebrew pack to hold elements." },
  { id: "problems", title: "Problems", trail: ["Element"], body: "What is wrong or missing in the open element." },
];

/** Fields every form starts with, in view as soon as an element opens. */
const PLAIN_FIELDS: ReadonlySet<string> = new Set(["name", "edition", "source"]);
const findable = (f: HomebrewFieldSpec): boolean => !f.expert && !f.readOnly && !PLAIN_FIELDS.has(f.key);

const slug = (s: string): string => s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
/** "GENERAL" as people read it. */
export const plainLabel = (s: string): string => (s === s.toUpperCase() ? s.charAt(0) + s.slice(1).toLowerCase() : s);
const words = (parts: readonly (string | undefined)[]): string => parts.filter(Boolean).join(" ");

function fieldPlaces(kinds: readonly HomebrewKindDescriptor[]): Place[] {
  const byKey = new Map<string, Map<string, { kind: HomebrewKindDescriptor; field: HomebrewFieldSpec }[]>>();
  for (const kind of kinds) for (const field of kind.fields.filter(findable)) {
    const labels = byKey.get(field.key) ?? new Map<string, { kind: HomebrewKindDescriptor; field: HomebrewFieldSpec }[]>();
    labels.set(field.label, [...(labels.get(field.label) ?? []), { kind, field }]);
    byKey.set(field.key, labels);
  }
  return [...byKey].flatMap(([key, labels]) => [...labels].map(([label, on]): Place => {
    const { field } = on[0]!;
    return {
      id: `field:${key}${labels.size > 1 ? `#${slug(label)}` : ""}`, group: "field", title: label, key, trail: [], kinds: on.map((o) => o.kind.id),
      body: words([field.section, field.help, ...(field.choices ?? []).map((c) => c.label), ...(on.length <= 6 ? on.map((o) => o.kind.label) : [])]),
    };
  }));
}

/** Every label and choice of a rule's fields. */
const deepWords = (fields: readonly { label: string; help?: string; choices?: readonly { label: string }[]; fields?: readonly unknown[] }[]): string =>
  fields.map((f) => words([f.label, f.help, ...(f.choices ?? []).map((c) => c.label), f.fields ? deepWords(f.fields as Parameters<typeof deepWords>[0]) : ""])).join(" ");

/** The rule an effect-only one is added inside (a toggle's "While on"). */
export const EFFECT_HOLDER = "toggle";

function rulePlaces(blocks: readonly HomebrewBlockSpec[]): Place[] {
  const holder = blocks.find((b) => b.kind === EFFECT_HOLDER);
  return blocks.filter((b) => !b.coreOnly).map((b) => ({
    id: `rule:${b.kind}`, group: "rule", title: b.label, key: b.kind, kinds: [], body: words([b.groupLabel, deepWords(b.fields)]), ...(b.effectOnly ? { effectOnly: true } : {}),
    picks: b.fields.filter((f) => f.required && (f.choices?.length ?? 0) > 0 && (f.control === "chips" || f.control === "combo")),
    trail: ["Rules", "Add rule", ...(b.effectOnly && holder ? [holder.label, "While on"] : [b.groupLabel])],
  }));
}

const ABILITIES = ["strength", "dexterity", "constitution", "intelligence", "wisdom", "charisma"] as const;
const FAMILIES: readonly { as: string; pattern: RegExp }[] = [
  { as: "{ability}", pattern: new RegExp(`^((?:companion:)?)(${ABILITIES.join("|")})(?=$|:)`) },
  { as: "{skill}", pattern: /^()(acrobatics|animal handling|arcana|athletics|deception|history|insight|intimidation|investigation|medicine|nature|perception|performance|persuasion|religion|sleight of hand|stealth|survival)(?=:)/ },
  { as: "{ability}", pattern: new RegExp(`^(spellcasting:(?:attack|dc):)(${ABILITIES.map((a) => a.slice(0, 3)).join("|")})(?=$|:)`) },
  { as: "{mode}", pattern: /^((?:innate )?speed:)(fly|swim|climb|burrow)(?=$|:)/ },
];

/** A statistic's family ("stealth:misc" -> "{skill}:misc") and the member it is. */
function familyOf(name: string): { family: string; member: string } {
  for (const f of FAMILIES) {
    const m = f.pattern.exec(name);
    if (m) return { family: name.replace(f.pattern, `$1${f.as}`), member: m[2]! };
  }
  return { family: name, member: "" };
}

/** Read by formulas, never changed by a rule. */
const READ_ONLY_STATS = /^(?:level|proficiency)(?=$|:)/;
const FAMILY_WORD: Readonly<Record<string, string>> = { "{ability}": "any ability", "{skill}": "any skill", "{mode}": "flying, swimming, climbing or burrowing" };
/** What a family's own number is called ("Skill bonus", not "Bonus"). */
const FAMILY_NOUN: Readonly<Record<string, string>> = { "{ability}": "Ability", "{skill}": "Skill" };

function statPlaces(groups: readonly HomebrewStatGroup[], blocks: readonly HomebrewBlockSpec[]): Place[] {
  const rule = blocks.find((b) => b.kind === "stat");
  if (!rule) return [];
  const families = new Map<string, { group: HomebrewStatGroup; members: Map<string, HomebrewStatEntry> }>();
  for (const group of groups) for (const stat of group.stats) {
    if (READ_ONLY_STATS.test(stat.name)) continue;
    const { family, member } = familyOf(stat.name);
    const known = families.get(family) ?? { group, members: new Map<string, HomebrewStatEntry>() };
    families.set(family, { group: known.group, members: new Map([...known.members, [member, stat]]) });
  }
  return [...families].map(([family, { group, members }]): Place => {
    const [member, first] = [...members][0]!;
    const kind = Object.keys(FAMILY_WORD).find((k) => family.includes(k));
    // "Strength saving throw bonus" -> "Saving throw bonus (any ability)": the family's name without its first member's
    const bare = kind ? first.label.replace(new RegExp(`\\s*[(,]?\\s*\\b(?:${member}\\w*|strength|flying|acrobatics)\\b\\)?`, "i"), "").trim() : first.label;
    const noun = kind ? FAMILY_NOUN[kind] : undefined;
    const named = noun && family.startsWith(kind!) && !bare.toLowerCase().startsWith("saving") ? `${noun} ${bare.toLowerCase()}` : `${bare.charAt(0).toUpperCase()}${bare.slice(1)}`;
    const title = kind ? `${named} (${FAMILY_WORD[kind]})` : first.label;
    return { id: `stat:${family}`, group: "stat", title, key: family, trail: ["Rules", "Add rule", rule.label], kinds: [], stats: members, statGroup: group.id, body: group.label };
  });
}

function howPlaces(blocks: readonly HomebrewBlockSpec[], stats: readonly Place[]): Place[] {
  return HOW_TO.flatMap((how): Place[] => {
    const rule = blocks.find((b) => b.kind === how.rule);
    if (!rule) return [];
    const family = how.statFamily ? stats.find((p) => p.key === how.statFamily) : undefined;
    return [{ id: `how:${how.id}`, group: "how", title: how.title, key: how.rule, trail: ["Rules", "Add rule", rule.label], kinds: [], body: how.body, how,
      ...(family?.stats ? { stats: family.stats } : {}) }];
  });
}

const RULE_GROUPS: ReadonlySet<PlaceGroup> = new Set(["rule", "stat", "how"]);
/** Opens a rule. */
export const isRulePlace = (place: Place): boolean => RULE_GROUPS.has(place.group);

/** The kinds, fields, rules, statistics, "how do I" answers and commands, in that order. */
export function buildPlaces(kinds: readonly HomebrewKindDescriptor[], blocks: readonly HomebrewBlockSpec[], stats: readonly HomebrewStatGroup[]): Place[] {
  const statistics = statPlaces(stats, blocks);
  return [
    ...kinds.map((k): Place => ({ id: `kind:${k.id}`, group: "kind", title: k.label, key: k.id, trail: k.group === "child" ? [] : ["New element"], kinds: [k.id], body: words([k.pluralLabel, k.description]) })),
    ...fieldPlaces(kinds),
    ...rulePlaces(blocks),
    ...statistics,
    ...howPlaces(blocks, statistics),
    ...ACTIONS.map((a): Place => ({ id: `action:${a.id}`, group: "action", title: a.title, key: a.id, trail: a.trail, kinds: [], body: a.body })),
  ];
}

/** Statistics of one SRD feature ("Sneak Attack die") answer after the rule that makes such a feature. */
const FEATURE_STATS: ReadonlySet<string> = new Set(["attacks", "classCounters", "companion"]);
const STAT_SHARE = 0.92;
const FEATURE_STAT_SHARE = 0.75;
const FITS_OPEN = 1.12;
const OFF_OPEN = 0.85;

/** How much a place is lifted or lowered: what fits the open element comes first, a single feature's numbers last. */
export function favourOf(place: Place, openKinds: ReadonlySet<string>): number {
  const own = place.group === "stat" ? (FEATURE_STATS.has(place.statGroup ?? "") ? FEATURE_STAT_SHARE : STAT_SHARE) : 1;
  if (openKinds.size === 0 || place.group !== "field") return own;
  return own * (place.kinds.some((k) => openKinds.has(k)) ? FITS_OPEN : OFF_OPEN);
}

export type Phrases = Readonly<Record<string, readonly string[]>>;

export const docsOf = (places: readonly Place[], phrases: Phrases): SearchDoc[] =>
  places.map((p) => ({ id: p.id, title: p.title, phrases: phrases[p.id] ?? [], body: p.body }));

export interface RuleStart {
  kind: string;
  /** The fields known already. */
  preset: Readonly<Record<string, unknown>>;
  hint?: string;
}

/** The new rule a place opens, filled in as far as the place and the typed words say. */
export function ruleStart(place: Place, query: string, edition: Ruleset | null): RuleStart {
  const member = memberOf(place, query);
  const stat = member ? { name: member.name } : {};
  if (place.how) return { kind: place.key, preset: { ...stat, ...place.how.preset?.(edition) }, hint: place.how.hint };
  if (place.group === "stat") return { kind: "stat", preset: stat, ...(member ? {} : { hint: `Under Statistic, pick the one to change: ${place.title}.` }) };
  if (place.effectOnly) return { kind: EFFECT_HOLDER, preset: {}, hint: `Name the state, then add “${place.title}” under While on.` };
  return { kind: place.key, preset: pickedIn(place.picks ?? [], query) };
}

/** The choices the typed words name ("bonus to stealth" -> Skills: Stealth). A single choice is filled in only when they
 * name just one. */
function pickedIn(fields: readonly HomebrewFieldSpec[], query: string): Readonly<Record<string, unknown>> {
  const typed = new Set(rawWords(query).map(stem));
  const isNamed = (text: string): boolean => { const names = rawWords(text).map(stem); return names.length > 0 && names.every((n) => typed.has(n)); };
  return Object.fromEntries(fields.flatMap((f): [string, unknown][] => {
    const named = (f.choices ?? []).filter((c) => isNamed(c.label) || isNamed(c.value)).map((c) => c.value);
    if (named.length === 0 || (f.control === "combo" && named.length > 1)) return [];
    return [[f.key, f.control === "chips" ? named : named[0]]];
  }));
}

/** The statistic of a family the typed words name ("bonus to stealth" -> Stealth bonus); null when they name none, or when
 * the statistic needs a class or level picked first. */
export function memberOf(place: Place, query: string): HomebrewStatEntry | null {
  if (!place.stats) return null;
  const only = place.stats.get("");
  if (only) return only.classScoped ? null : only;
  const typed = rawWords(query).map(stem).filter((t) => classOf(t));
  for (const [member, stat] of place.stats) {
    const names = rawWords(member).map(stem);
    if (typed.some((t) => names.some((n) => n === t || (n.length >= 3 && t.startsWith(n)) || (t.length === 3 && n.startsWith(t))))) return stat;
  }
  return null;
}
