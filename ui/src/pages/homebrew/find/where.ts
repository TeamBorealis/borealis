import type { HomebrewElementSummary, HomebrewFieldSpec, HomebrewForm, HomebrewKindDescriptor, Ruleset } from "../../../api/contract";
import { entriesOf, generatedOf, levelOfChild, nameOf } from "../class/children";
import { otherEdition, shownForEdition } from "../editions";
import { SECTION_FIELDS } from "../problems";
import { isRulePlace, type Place, plainLabel } from "./places";

/** Where a place is in an element of one kind: a sub-tab and field, in the element itself or in a part of it. */
export interface Spot {
  tab: string;
  field: string;
  /** The kind of the part that holds it (a class's feature); absent = the element itself. */
  part?: HomebrewKindDescriptor;
  /** The element's Spellcasting feature holds it (the SPELLCASTING tab). */
  caster?: boolean;
}

/** Where a new part opens: at its name. */
const NEW_PART = "name";
const LEVELS_FIELD = "levels";
const CASTER_TAB = "spellcasting";
/** Kinds whose rules belong in their features or traits; their own list is for the rest. */
const PARTS_FIRST: ReadonlySet<string> = new Set(["class", "subclass", "species", "race", "subRace", "raceVariant", "background"]);
/** The fields a part's window shows (`ChildDialog`). */
const PART_FIELDS: ReadonlySet<string> = new Set(["summary", "rules", "description", "sheet", "options", "expandedSpells"]);
const MADE_BY_CLASS = "Made by the class";

const blocksField = (k: HomebrewKindDescriptor): HomebrewFieldSpec | undefined => k.fields.find((f) => f.control === "blocks");

/** The parts an element of `kind` can hold, each with the field that lists them. */
function partsOf(kind: HomebrewKindDescriptor, kinds: readonly HomebrewKindDescriptor[]): { part: HomebrewKindDescriptor; holder: HomebrewFieldSpec }[] {
  return kinds.filter((k) => k.parentKinds.includes(kind.id)).flatMap((part) => {
    const holder = kind.fields.find((f) => (f.control === "levels" || f.control === "children") && (f.picker?.types ?? []).some((t) => part.elementTypes.includes(t)));
    return holder ? [{ part, holder }] : [];
  });
}

/** Where `place` is in an element of `kind`, best first; none when the kind has no such place. `form` leaves out fields
 * its edition does not show. */
export function spotsIn(kind: HomebrewKindDescriptor, place: Place, kinds: readonly HomebrewKindDescriptor[], edition: Ruleset | null = null, form: HomebrewForm | null = null): Spot[] {
  const parts = partsOf(kind, kinds).filter(({ holder }) => shownForEdition(holder, edition, form?.fields[holder.key]));
  if (place.group === "kind") {
    const direct = parts.filter(({ part }) => part.id === place.key).map(({ part, holder }): Spot => ({ tab: holder.tab, field: NEW_PART, part }));
    // a part of a part (a trait's lineage option) is made in the part's own window
    return direct.length > 0 ? direct : parts.flatMap(({ part, holder }) =>
      partsOf(part, kinds).filter((inner) => inner.part.id === place.key && !otherEdition(inner.holder, edition)).map((inner): Spot => ({ tab: holder.tab, field: inner.holder.key, part })));
  }
  if (isRulePlace(place)) {
    const own = blocksField(kind);
    const mine: Spot[] = own ? [{ tab: own.tab, field: own.key }] : [];
    if (!PARTS_FIRST.has(kind.id)) return mine;
    return [...parts.filter(({ part }) => blocksField(part)).map(({ part, holder }): Spot => ({ tab: holder.tab, field: holder.key, part })), ...mine];
  }
  if (place.group !== "field" || !(place.kinds.includes(kind.id) || parts.some(({ part }) => place.kinds.includes(part.id)))) return [];
  const own = place.kinds.includes(kind.id) ? kind.fields.find((f) => f.key === place.key) : undefined;
  if (own) return shownForEdition(own, edition, form?.fields[own.key]) ? [{ tab: own.tab, field: own.key }] : [];
  return parts.filter(({ part }) => place.kinds.includes(part.id)).flatMap(({ part, holder }): Spot[] => {
    const field = part.fields.find((f) => f.key === place.key);
    if (!field || otherEdition(field, edition)) return [];
    if (SECTION_FIELDS.includes(field.key) && kind.tabs.some((t) => t.id === CASTER_TAB)) return [{ tab: CASTER_TAB, field: field.key, caster: true }];
    if (field.section === MADE_BY_CLASS) return [{ tab: holder.tab, field: holder.key }];
    return PART_FIELDS.has(field.key) || field.control === "children" ? [{ tab: holder.tab, field: field.key, part }] : [];
  });
}

/** One answer to "Where?" in the open element. */
export interface Choice {
  id: string;
  label: string;
  detail: string;
  spot: Spot;
  /** An existing part of the element. */
  childKey?: string;
  /** Makes the part first, at this level when its list has levels. */
  make?: { part: HomebrewKindDescriptor; level?: number };
}

/** The level a new feature starts at: a subclass's own first level, else 1. */
function newLevel(form: HomebrewForm): number {
  const gained = form.fields.levelGained;
  return typeof gained === "number" ? gained : form.kind === "subclass" ? 3 : 1;
}

/** The answers to "Where?" for `place` in the open element: its parts, a new part, the element itself. One answer needs no
 * question. */
export function choicesIn(form: HomebrewForm, kind: HomebrewKindDescriptor, place: Place, kinds: readonly HomebrewKindDescriptor[], edition: Ruleset | null): Choice[] {
  const made = kind.id === "class" ? generatedOf(form) : {};
  const generated = new Set(Object.values(made).map((c) => c?.key));
  return spotsIn(kind, place, kinds, edition, form).flatMap((spot, i): Choice[] => {
    const { part } = spot;
    if (!part) {
      const own = i > 0 ? `${nameOf(form, `The ${kind.label.toLowerCase()}`)} itself` : nameOf(form, `New ${kind.label.toLowerCase()}`);
      return [{ id: `own:${spot.field}`, label: own, detail: tabLabel(kind, spot.tab), spot }];
    }
    const holder = partsOf(kind, kinds).find((p) => p.part.id === part.id)!.holder;
    const levelled = holder.control === "levels";
    const noun = part.label.toLowerCase();
    const add: Choice = { id: `new:${part.id}`, label: `New ${noun}`, detail: levelled ? `At level ${newLevel(form)}; you can change the level` : tabLabel(kind, spot.tab), spot, make: { part, ...(levelled ? { level: newLevel(form) } : {}) } };
    if (place.group === "kind" && spot.field === NEW_PART) return [add];
    const listed = new Set(entriesOf(form, holder.key).map((e) => e.child));
    const existing = form.children.filter((c) => c.kind === part.id && c.key && listed.has(c.key) && !generated.has(c.key)).map((c): Choice => {
      const level = levelled ? levelOfChild(form, LEVELS_FIELD, c.key!) : undefined;
      return { id: `part:${c.key}`, label: nameOf(c, `New ${noun}`), detail: level === undefined ? part.label : `${part.label}, level ${level}`, spot, childKey: c.key! };
    });
    return [...existing, add];
  });
}

export const tabLabel = (kind: HomebrewKindDescriptor, tab: string): string => plainLabel(kind.tabs.find((t) => t.id === tab)?.label ?? tab);

/** Some element has the place on a screen: a few fields of parts are written by their rules and shown nowhere. */
export const canReach = (place: Place, kinds: readonly HomebrewKindDescriptor[]): boolean =>
  place.group === "action" || isRulePlace(place) || (place.group === "kind" && kinds.find((k) => k.id === place.key)?.group !== "child")
  || kinds.some((k) => k.group !== "child" && spotsIn(k, place, kinds).length > 0);

/** The kinds a new element can be made of to reach `place`: what players make most first, the small types only when they
 * alone have it. `edition`: the new element's, when the pack has only one. */
export function kindsFor(place: Place, kinds: readonly HomebrewKindDescriptor[], edition: Ruleset | null = null): HomebrewKindDescriptor[] {
  const fit = kinds.filter((k) => k.group !== "child" && spotsIn(k, place, kinds, edition).length > 0);
  const main = fit.filter((k) => k.group === "main");
  return main.length > 0 ? main : fit;
}

/** The pack's elements that have `place`, each in its own edition (else the pack's only one, `edition`). */
export const elementsFor = (place: Place, rows: readonly HomebrewElementSummary[], kinds: readonly HomebrewKindDescriptor[], edition: Ruleset | null = null): HomebrewElementSummary[] =>
  rows.filter((r) => {
    const kind = kinds.find((k) => k.id === r.kind);
    return kind !== undefined && spotsIn(kind, place, kinds, r.edition ?? edition).length > 0;
  });

const MANY_KINDS = 4;

/** The path a result shows, from the element down ("Class", "Levels", "Class feature", "Rules", "Add rule", ...), for the
 * open kind when it has the place. */
export function pathOf(place: Place, kinds: readonly HomebrewKindDescriptor[], open: HomebrewKindDescriptor | null): string[] {
  if (place.group === "action") return [...place.trail];
  if (place.group === "kind" && place.trail.length > 0) return [...place.trail];
  const at = open ? spotsIn(open, place, kinds)[0] : undefined;
  if (isRulePlace(place)) {
    if (!open || !at) return ["Any element", ...place.trail];
    return [open.label, ...(at.part ? [tabLabel(open, at.tab), at.part.label] : []), ...place.trail];
  }
  const host = open && at ? open : kinds.find((k) => k.group !== "child" && spotsIn(k, place, kinds).length > 0);
  const spot = host ? spotsIn(host, place, kinds)[0] : undefined;
  if (!host || !spot) return [...place.trail];
  const hosts = kindsFor(place, kinds);
  const name = open && at ? open.label : hosts.length > MANY_KINDS ? "Any element" : hosts.map((k) => k.label).join(" / ");
  return [name, tabLabel(host, spot.tab), ...(spot.part && !(place.group === "kind" && spot.field === NEW_PART) ? [spot.part.label] : [])];
}
