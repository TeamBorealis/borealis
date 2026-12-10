// The block catalogue for the web mock: a copy of crates/borealis-sheet/src/sheet_layout/catalogue.rs (spec §6).
// Regenerate by hand when the Rust catalogue changes; `sheet-layouts.test.ts` checks the built-in layouts only use these kinds.
import type { ArrangementInfo, BlockFitId, BlockGroupId, BlockKindInfo, FrameId, LayoutCatalogue } from "../types/sheetLayout";

const a = (id: string, name: string, w: number, h: number): ArrangementInfo => ({ id, name, w, h, classic: id.startsWith("classic") });
const k = (id: string, name: string, group: BlockGroupId, fit: BlockFitId, repeat: boolean, core: boolean, frame: FrameId, title: string | null, arrangements: ArrangementInfo[]): BlockKindInfo =>
  ({ id, name, group, fit, repeat, core, frame, title, arrangements });

export const MOCK_BLOCK_KINDS: readonly BlockKindInfo[] = [
  k("header", "Character header", "core", "whole", true, true, "open", null, [a("full", "Full", 6, 5), a("slim", "Slim strip", 6, 3), a("classic", "Classic: name box + details", 12, 5)]),
  k("abilities", "Ability scores", "core", "whole", false, true, "open", null, [a("nested", "Column with skills nested", 4, 40), a("column", "Column, saves only", 3, 24), a("row", "Row of six", 12, 5), a("grid", "Grid 3 x 2", 6, 10), a("classic", "Classic: score boxes", 2, 36)]),
  k("saves", "Saving throws", "core", "flow", false, false, "open", "Saving throws", [a("column", "Column", 3, 8), a("two-rows", "Two rows", 6, 4), a("classic", "Classic: bubbles", 3, 8)]),
  k("skills", "Skills", "core", "flow", false, true, "open", "Skills", [a("one-column", "1 column", 3, 20), a("two-columns", "2 columns", 6, 11), a("three-columns", "3 columns", 9, 8), a("classic", "Classic: bubbles, value first", 3, 21)]),
  k("passives", "Passive scores", "core", "flow", false, false, "line", "Passive scores", [a("list", "List", 3, 4), a("classic", "Classic: pill", 3, 3)]),
  k("stats", "Combat stats", "core", "whole", false, false, "open", null, [a("row", "Row", 6, 4), a("grid", "Grid 3 x 2", 4, 7), a("classic", "Classic: inspiration + proficiency", 3, 4)]),
  k("vitals", "Vitals", "core", "whole", false, true, "open", null, [a("row", "One row", 6, 6), a("stacked", "Stacked", 4, 14), a("classic", "Classic: AC/initiative/speed, HP, dice", 3, 18)]),
  k("attacks", "Attacks", "combat", "flow", true, true, "open", "Weapons & damage cantrips", [a("full", "Full table", 6, 5), a("compact", "Name, hit, damage", 3, 5), a("classic", "Classic: name, bonus, damage + notes", 3, 10)]),
  k("features", "Features & traits", "combat", "flow", true, true, "open", "Features & traits", [a("full", "Full text", 4, 8), a("summary", "One-line summary", 3, 6), a("names", "Names only", 3, 4)]),
  k("uses", "Limited uses", "combat", "flow", true, false, "open", "Limited uses", [a("table", "Table", 4, 4)]),
  k("senses", "Senses & defenses", "combat", "flow", false, false, "open", "Senses & defenses", [a("list", "List", 4, 4)]),
  k("proficiencies", "Proficiencies & languages", "combat", "flow", false, false, "open", "Training & proficiencies", [a("list", "List", 4, 5)]),
  k("conditions", "Conditions & exhaustion", "combat", "whole", false, false, "open", "Conditions", [a("grid", "Grid", 6, 5), a("column", "Column", 3, 12)]),
  k("slots", "Spellcasting & slots", "spells", "whole", true, true, "open", "Spellcasting", [a("row", "Row of 9 levels", 6, 5), a("grid", "Grid 3 x 3", 4, 10), a("classic", "Classic: casting header", 12, 4)]),
  k("spells", "Spell list", "spells", "flow", true, true, "open", "Spells", [a("full", "Full table", 8, 8), a("by-level", "By level, names", 3, 6), a("basic", "Basic fixed rows", 12, 30), a("classic", "Classic: by level, 3 columns", 12, 20)]),
  k("equipment", "Equipment", "gear", "flow", true, true, "open", "Equipment", [a("table", "Table", 5, 6), a("list", "Two-column list", 6, 5), a("classic", "Classic: coins + list", 3, 14)]),
  k("attunement", "Attunement", "gear", "whole", false, false, "line", "Attunement", [a("column", "Column", 3, 4), a("row", "Row", 6, 3)]),
  k("coins", "Coins & carrying", "gear", "whole", false, false, "line", "Coins & carrying", [a("row", "Row", 6, 4), a("column", "Column", 2, 8)]),
  k("portrait", "Portrait", "story", "whole", false, false, "line", null, [a("framed", "Framed", 3, 8)]),
  k("appearance", "Appearance", "story", "flow", false, false, "open", "Appearance", [a("fields", "Fields", 4, 6)]),
  k("personality", "Personality", "story", "flow", false, false, "open", "Personality", [a("grid", "2 x 2 grid", 6, 8), a("column", "Column", 3, 14), a("classic", "Classic: captioned boxes", 4, 14)]),
  k("story", "Story text", "story", "flow", true, false, "open", "Backstory", [a("text", "Text", 3, 6)]),
  k("notes", "Notes", "story", "fill", true, false, "open", "Notes", [a("lines", "Lines", 2, 3)]),
  k("companion", "Companion", "story", "flow", true, false, "card", "Companion", [a("stat-block", "Stat block", 6, 16)]),
];

export const MOCK_LAYOUT_CATALOGUE: LayoutCatalogue = {
  kinds: [...MOCK_BLOCK_KINDS],
  grid: { columns: 12, rows: 58, floor: 2, textFloor: 5.5, textWarn: 6, baseRange: [6, 10], minRange: [5.5, 8] },
};

export const kindInfo = (id: string): BlockKindInfo | undefined => MOCK_BLOCK_KINDS.find((x) => x.id === id);
