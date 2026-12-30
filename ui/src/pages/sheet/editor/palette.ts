/**
 * What the Add block list offers besides the catalogue's kinds (GitHub #142): a features block for one group of features.
 * Such an entry's id is `kind:group`; the block it adds is an ordinary features block with that `groups` option.
 */

/** The groups a features block can show; together the last four show every feature. */
export const FEATURE_GROUPS = [
  { value: "all", label: "All features & traits" },
  { value: "class", label: "Class features" },
  { value: "species", label: "Species traits" },
  { value: "feats", label: "Feats" },
  { value: "other", label: "Background & other" },
] as const;

/** The groups that each need a block of their own when no block shows every feature. */
export const SINGLE_GROUPS: readonly string[] = FEATURE_GROUPS.slice(1).map((g) => g.value);

const SEPARATOR = ":";

/** The catalogue kind of a list entry (`features:class` is a features block). */
export const baseKind = (id: string): string => id.split(SEPARATOR, 1)[0] ?? id;

/** The group a list entry's block shows, or undefined for a plain kind. */
function groupOf(id: string) {
  const value = id.slice(baseKind(id).length + SEPARATOR.length);
  return FEATURE_GROUPS.find((g) => g.value === value);
}

/** The entries listed after a kind, by id. */
export const variantsOf = (kind: string): string[] => (kind === "features" ? SINGLE_GROUPS.map((g) => `${kind}${SEPARATOR}${g}`) : []);

/** The name of an entry that is not a plain kind. */
export const variantName = (id: string): string | undefined => groupOf(id)?.label;

/** The entry a block belongs to: `features:class` for a features block that shows only class features. */
export function entryOf(block: { kind: string; options?: Record<string, unknown> }): string {
  const entry = `${block.kind}${SEPARATOR}${String(block.options?.groups ?? "")}`;
  return variantsOf(block.kind).includes(entry) ? entry : block.kind;
}

/** The options a new block of the entry starts with. */
export function variantOptions(id: string): Record<string, unknown> | undefined {
  const group = groupOf(id);
  return group && { groups: group.value };
}
