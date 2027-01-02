import type { AbilityKey, AbilityRecord, ArmorFacts, ElementRef, Ruleset, SpellFacts } from "./core";
import type { AttackMastery, PlayState } from "./play";

export type AbilityMethod = "point_buy" | "standard_array" | "roll_3d6" | "roll_4d6" | "manual";

export type BuilderTab =
  | "race"
  | "class"
  | "background"
  | "abilities"
  | "feats"
  | "languages"
  | "proficiencies"
  | "companion"
  | "spells";

/** Gender is a free string; the UI offers suggestions. */
export interface CharacterSummary {
  id: string;
  name: string;
  /** e.g. "Elf Wizard 3" */
  build: string;
  level: number;
  ruleset: Ruleset;
  /** data: URL or null (UI falls back to a generated monogram). */
  portrait: string | null;
  favorite: boolean;
  group: string;
  updatedAt: string;
  path: string | null;
  /** Content an Aurora import referenced that is still not installed (0 when none). */
  missingContent: number;
}

export interface CharacterOptions {
  multiclassing: boolean;
  feats: boolean;
  averageHp: boolean;
  /** House rule: allow point-buy to exceed the budget (the "custom" toggle). */
  pointBuyUnrestricted: boolean;
  /** Attunement limit (default 3). */
  attunementLimit: number;
  /** HR3 house rule (GitHub #24): feats can be picked whatever their prerequisites; such picks are marked. */
  ignoreFeatPrerequisites: boolean;
  /** HR3 house rule: multiclassing ignores the ability score prerequisites (the own class is still never offered). */
  ignoreMulticlassPrerequisites: boolean;
  /** Custom option ids from installed content -> enabled. */
  custom: Record<string, boolean>;
}

export interface OptionDef {
  id: string;
  name: string;
  description: string;
  /** Forced by the ruleset (cannot be toggled). */
  locked: boolean;
  /** The option's `default` setter: checked when a new character is made. */
  defaultOn: boolean;
}

export interface NewCharacterRequest {
  name: string;
  ruleset: Ruleset;
  startingLevel: number;
  gender: string;
  abilityMethod: AbilityMethod;
  options: Partial<CharacterOptions>;
  portrait?: string | null;
  group?: string;
}

/* ---------- Selection slots ---------- */

export interface SelectionSlot {
  /** Stable key = (owner element, rule index, ordinal). */
  id: string;
  tab: BuilderTab;
  /** Class-slot id this slot is grouped under (multiclass), else null. */
  groupId: string | null;
  /** The multiclass label of a grouped slot; for a spell slot with no class (`classSlotId` null), its source ("Magic Initiate (Cleric)"). */
  groupLabel: string | null;
  /** Spell slots: `ClassSpellcasting.classSlotId` of the class the spell is learned for, else null (feat, species, other). */
  classSlotId: string | null;
  title: string;
  elementType: ElementRef["type"];
  /** 1-based pick number and total picks of the owning rule ("2 of 3"). */
  ordinal: number;
  of: number;
  required: boolean;
  /** Only one candidate / granted by rule: cannot be changed. */
  locked: boolean;
  chosen: ElementRef | null;
  requiredLevel: number | null;
  /** The filled spell may be replaced now (level-up swap rule; never 2014 cantrips). */
  allowReplace: boolean;
  hint: string | null;
  /** Level the slot was gained at: the rule level, or the class level it reopened at. */
  gainedOnLevel: number;
  /** Picks replaced in this slot, oldest first (Magic > Spellcasting "Replaced" column). */
  replaced: ReplacedPick[];
  /** An open slot that offers nothing: what hides its options (U14). Null when it has options or nothing would match. */
  emptyReason: SlotEmptyReason | null;
  /** An open Class list that offers classes: the ones only the other edition has (U14). Null when none are missing. */
  leftOut: OtherEditionOptions | null;
  /** Content behind this choice that can't be read (GitHub #11, C1), shown on the choice instead of a notice. */
  problem: string | null;
  /** HR3: the chosen feat or multiclass does not meet its prerequisites (taken under a prerequisite house rule). */
  prerequisitesUnmet: boolean;
  /** Shared selection-point budget used by this slot, if any. */
  selectionBudget?: SelectionBudgetSummary | null;
}

export interface SelectionBudgetSummary {
  name: string;
  maximum: number;
  spent: number;
  remaining: number;
  exceeded: boolean;
}

/** Why an open slot offers nothing (U14, GitHub #10). */
export interface SlotEmptyReason {
  /** Options of the other edition that pass every other filter. */
  otherEdition: OtherEditionOptions | null;
  /** Options that only the character's source restriction hides. */
  restricted: number;
}

/** Options of the other edition that a slot does not offer. */
export interface OtherEditionOptions {
  edition: Ruleset;
  /** Never usable by a character of this edition (R4: classes never cross): a character of `edition` is needed. */
  rejected: number;
  /** Usable, but this character does not allow the other edition for new picks. */
  notAllowed: number;
}

/** Classes a new character of each edition is offered (New Character dialog, U14). */
export interface ClassCounts {
  dnd2014: number;
  dnd2024: number;
}

/** A pick replaced in a selection slot (spell retraining). */
export interface ReplacedPick {
  id: string;
  name: string;
  /** Class level at which it was replaced. */
  level: number;
}

export interface SelectionProgress {
  total: number;
  remaining: number;
  nextSlotId: string | null;
  byTab: Record<BuilderTab, number>;
}

/* ---------- Levels ---------- */

export interface ClassLevelInfo {
  slotId: string;
  classId: string | null;
  name: string | null;
  level: number;
  hitDie: number;
  isMain: boolean;
  subclass: ElementRef | null;
  /** Per-level hit die values used; index 0 = level 1 (fixed max for main class): the roll, or the average. */
  hpRolls: number[];
  /** Per level: true when the level has no roll and uses the average (false for the main class's level 1, always the max). */
  hpAverage: boolean[];
  multiclassPrerequisite: string | null;
  /** HR3: a multiclass taken without meeting its prerequisites ("Ignore multiclass prerequisites"). */
  prerequisitesUnmet: boolean;
}

export interface LevelState {
  total: number;
  xp: number;
  /** XP needed for the next level, null at level 20. */
  nextLevelXp: number | null;
  currentLevelXp: number;
  /** XP crossed a threshold -> show a prompt, never auto-level. */
  levelUpAvailable: boolean;
  canLevelUp: boolean;
  canLevelDown: boolean;
  canMulticlass: boolean;
  multiclassBlockedReason: string | null;
  classes: ClassLevelInfo[];
}

/* ---------- Abilities ---------- */

export interface RollRecord {
  ability: AbilityKey;
  dice: number[];
  total: number;
}

export interface PointBuyState {
  budget: number;
  spent: number;
  remaining: number;
  costs: Record<number, number>;
  min: number;
  max: number;
  unrestricted: boolean;
}

export interface StandardArrayState {
  values: number[];
  assigned: AbilityRecord<number | null>;
  unassigned: number[];
}

export interface AbilityState {
  method: AbilityMethod;
  base: AbilityRecord<number>;
  /** Total bonus from race / background / ASIs / items. */
  bonus: AbilityRecord<number>;
  bonusSources: AbilityRecord<string[]>;
  final: AbilityRecord<number>;
  modifier: AbilityRecord<number>;
  /** Ability check bonus: the modifier plus bonuses to every ability check and to every D20 Test (2024 Exhaustion). */
  check: AbilityRecord<number>;
  save: AbilityRecord<{ bonus: number; proficient: boolean }>;
  cap: number;
  overCap: AbilityKey[];
  pointBuy: PointBuyState | null;
  standardArray: StandardArrayState | null;
  rolls: RollRecord[];
  /** Tester B11 (TV2): the main class's standard array from the ruleset's tables ("Suggested for Barbarian"); null without one. */
  suggested: SuggestedScores | null;
}

/** Base scores the ruleset suggests for a class (its standard array assignment). */
export interface SuggestedScores {
  className: string;
  scores: AbilityRecord<number>;
}

/* ---------- Derived stats ---------- */

export type Proficiency = "none" | "proficient" | "expertise";

export interface SkillEntry {
  key: string;
  name: string;
  ability: AbilityKey;
  bonus: number;
  proficiency: Proficiency;
}

export interface CharacterStats {
  proficiencyBonus: number;
  armorClass: number;
  initiative: number;
  speed: number;
  hpMax: number;
  passivePerception: number;
  skills: SkillEntry[];
  languages: string[];
  proficiencies: { label: string; values: string[] }[];
  /** Selected features / traits, for the overview panel. */
  features: { name: string; source: string }[];
}

/* ---------- Spellcasting ---------- */

export type SpellModel = "known" | "prepared" | "spellbook";

export interface SpellEntry {
  id: string;
  name: string;
  level: number;
  school: string;
  prepared: boolean;
  alwaysPrepared: boolean;
  origin: "class" | "race" | "feat" | "item";
  /** Selection slot holding this spell (for replace), if chosen via a slot. */
  slotId: string | null;
  canReplace: boolean;
  /** Prepared, but its source book is restricted on this character. */
  restrictedBySource?: boolean;
  concentration: boolean;
  ritual: boolean;
  /** Casting time, range, duration and V/S/M; null when the spell has no content element. */
  casting: SpellFacts | null;
  /** Source book the spell comes from (empty when unknown). */
  sourceName: string;
  /**
   * GitHub #51: the editions the spell was written for (both for an edition-neutral one). With `bundled`, it orders the
   * copies of one name in the class list's row (B-55 sec. 1.2).
   */
  rulesets?: Ruleset[];
  /** The spell comes from bundled content (the SRD packs). */
  bundled?: boolean;
  /** Ready to cast now: a known caster's known spell, otherwise a prepared or always-prepared one; cantrips always. */
  ready: boolean;
  /** B3: added to this class in the builder (an extra the DM grants). */
  added?: boolean;
  /** "Other Spells" only: where the spell came from (the invocation, the race), as Aurora's sheet appends it to the name. */
  grantedFrom?: string;
  /** The feature that grants it lets the character cast it without expending a spell slot (2024 Pact of the Chain's Find Familiar). */
  noSlot?: boolean;
}

export interface ClassSpellcasting {
  /**
   * Id of this block: a class's slot id (`main`, `multi-N`), or `caster-<name>` for a block of no class (a feat's, an
   * item's, Other Spells). Unique per block: the Magic page keys its tabs by it and `setSpellPrepared` takes it back.
   */
  classSlotId: string;
  className: string;
  /**
   * The block's casting ability; empty when it has none (an item's spells the content names no ability for, #68). Such a
   * block has no real save DC or attack bonus: they are 0 and are shown blank.
   */
  ability: AbilityKey | "";
  saveDc: number;
  attackBonus: number;
  /** What a spell attack roll adds: the attack bonus with every D20 Test modifier (2024 Exhaustion). */
  attackRoll: number;
  model: SpellModel;
  cantripsMax: number;
  cantripsKnown: number;
  preparedMax: number;
  preparedCount: number;
  /** Highest spell level the class can cast at this level. */
  maxSpellLevel: number;
  /** Pact Magic slots: a separate pool recovered on a short or long rest (never in `SpellcastingState.slots`). */
  pact: PactSlotRow | null;
  spells: SpellEntry[];
  /**
   * Aurora's "Other Spells": spells no other block lists (granted with no spellcasting name: an invocation's spell, a
   * race's innate spells). Play lists them without a Cast button; the Magic page leaves them out, as Aurora does.
   */
  other?: boolean;
}

/** Pact Magic slots: all of one level. */
export interface PactSlotRow {
  level: number;
  total: number;
}

export interface SpellSlotRow {
  level: number;
  total: number;
}

export interface SpellcastingState {
  classes: ClassSpellcasting[];
  slots: SpellSlotRow[];
  multiclassSlots: SpellSlotRow[] | null;
}

/* ---------- Inventory ---------- */

export type EquipSlot = "worn" | "primary" | "secondary" | "two-handed";
export type EquipRequest = EquipSlot | "auto" | "versatile";

export interface Coins {
  cp: number;
  sp: number;
  ep: number;
  gp: number;
  pp: number;
}
export type CoinKey = keyof Coins;

export interface InventoryItem {
  /** Instance id (not the content id). */
  id: string;
  itemId: string;
  name: string;
  displayName: string;
  category: string;
  quantity: number;
  weight: number;
  valueCp: number;
  equipped: EquipSlot | null;
  attuned: boolean;
  requiresAttunement: boolean;
  /** Printed attunement restriction such as "by a cleric, druid, or warlock"; absent when there is none. */
  attunementRestriction?: string | null;
  /** The character does not meet the restriction: equipping leaves it unattuned and Attune is refused. */
  attunementBarred?: boolean;
  /** Dice-valued charge maximums of this item (enter with `setRolledMax`, re-roll with `rerollMax`). */
  rolledCharges?: RolledCharges[];
  /** 0 = carried, 1/2 = stored in the named storage containers. */
  storage: 0 | 1 | 2;
  notes: string;
  listInInventory: boolean;
  /** Item-card flag ("show card"); absent on older hosts, treated as off. */
  showCard?: boolean;
  isPack: boolean;
  packContents: string[];
  isWeapon: boolean;
  /** The engine can equip it (Equip is offered); an item that cannot is used, and attuned, while carried. */
  equippable: boolean;
  /** Weapon facts for the 'add to attacks' flow; null for non-weapons. */
  weapon: {
    damage: string;
    damageType: string;
    properties: string;
    ability: AbilityKey;
    /** Weapon Mastery property (2024 content). */
    mastery: string | null;
    /** Normal/long range in feet, e.g. "80/320". */
    range: string | null;
  } | null;
  /** Armor columns; null for non-armor. */
  armor: ArmorFacts | null;
  /** U12: "Override requirements" is on for this line (its grants apply although their own requirements fail). */
  overrideRequirements: boolean;
  /** Names of what the equipped line grants that is withheld because its requirements fail (the line then offers the override). */
  withheldGrants: string[];
}

export interface InventoryState {
  items: InventoryItem[];
  coins: Coins;
  totalGp: number;
  carriedWeight: number;
  capacity: number;
  attunement: { used: number; max: number };
  storageNames: [string, string];
  /** E.g. "Attunement limit reached: equipped unattuned". Transient. */
  warnings: string[];
}

/* ---------- Manage ---------- */

export interface CharacterDetails {
  gender: string;
  playerName: string;
  alignment: string;
  deity: string;
  age: string;
  height: string;
  weight: string;
  eyes: string;
  skin: string;
  hair: string;
  features: string;
  backstory: string;
  personalityTraits: string;
  ideal: string;
  bond: string;
  flaw: string;
  trinket: string;
  notesLeft: string;
  notesRight: string;
  organization: string;
  allies: string;
  combatNotes: string;
  sheetAcNote: string;
  /** Additional treasure (free text). */
  treasure: string;
  /** Quest items (free text). */
  questItems: string;
  /** #87 the character's sheet design: "auto", "borealis" (also when the file has none, §14) or a design id. */
  sheetDesign: string;
  /** #87 the character's art amount (0-100); null = the app default (`sheet.artDefault`). */
  sheetArt: number | null;
}

/** B-191: element names the Manage Alignment and Deity pickers list (what the Alignment and Deity slots offer; empty when the content has none). */
export interface DetailChoices {
  alignment: string[];
  deity: string[];
}

export interface Attack {
  id: string;
  name: string;
  range: string;
  /** Free text when manual, computed (e.g. "+5") when auto. */
  attackBonus: string;
  damage: string;
  description: string;
  /** Linked ability for auto attacks. */
  ability: AbilityKey | null;
  auto: boolean;
  showInCombat: boolean;
  card: boolean;
  /** Computed (auto) attacks only: the weapon's 2024 mastery properties (usually one); `mastered` once chosen. */
  masteries?: AttackMastery[];
  /** Lowest d20 roll that is a critical hit (20 unless a feature lowers it). */
  critRange?: number;
  /** Damage dice never roll below this (Great Weapon Fighting). */
  dieFloor?: number | null;
  /** Off-hand damage when it differs (Light weapons). */
  offhandDamage?: string | null;
  /** Carried +N ammunition this weapon fires (its bonus is already in the attack and damage). */
  ammunition?: string | null;
  /** What an attack roll adds, D20 Test modifiers (2024 Exhaustion) included; null for a save row or a bonus that is not a number. */
  toHit?: number | null;
  /** Automatic rows whose ability the user may pick (weapons, the Unarmed Strike): the bonus and damage with each ability, for the editor's live preview. */
  abilityLines?: AttackAbilityLine[] | null;
  /** A hand-made row worked out from `ability` (GitHub #29): the modifier plus proficiency, and the typed dice plus the modifier. */
  calculated?: boolean;
}

/** An automatic attack row worked out with one ability. */
export interface AttackAbilityLine {
  ability: AbilityKey;
  attackBonus: string;
  damage: string;
}

export type CompanionRecovery = "manual" | "short_rest" | "long_rest" | "recharge";
export interface CompanionResource {
  id: string;
  name: string;
  maximum: number;
  used: number;
  recovery: CompanionRecovery;
  slotLevel?: number;
  source?: string;
  rechargeMin?: number;
}
export interface CompanionSpellPayment { resourceId: string; cost: number; castLevel: number }
export interface CompanionSpell {
  id: string;
  name: string;
  level: number;
  atWill: boolean;
  usesSlots: boolean;
  concentration: boolean;
  payments: CompanionSpellPayment[];
  source?: string;
}
export interface CompanionCast { spellId: string; resourceId?: string; castLevel: number }

export interface CompanionImprovementOption { id: string; name: string; cost: number; selected: boolean; eligible: boolean }
export interface CompanionImprovementGroup { id: string; name: string; maximum: number; spent: number; options: CompanionImprovementOption[] }
export interface CompanionPlay {
  damageTaken: number;
  temporaryHp: number;
  conditions: string[];
  resources: CompanionResource[];
  spells?: CompanionSpell[];
  concentration?: string | null;
  spellSaveDc?: number | null;
  spellAttackBonus?: number | null;
  sharedRest?: boolean;
  improvementChoices?: Record<string, string[]>;
  improvementGroups?: CompanionImprovementGroup[];
}

export interface CompanionState {
  /** `granted` for the companion a feature grants (a Companion select), `companion-<n>` for one added by hand. */
  id: string;
  /** A feature grants it: it is renamed here but changed or removed on the builder's Companion tab. */
  granted: boolean;
  creature: ElementRef | null;
  name: string;
  portrait: string | null;
  armorClass: number;
  hp: number;
  /** The armor class as text when the stat block prints it as a formula (shown instead of armorClass). */
  armorClassNote: string | null;
  /** The hit points as text when the stat block prints them as a formula (shown instead of hp). */
  hpNote: string | null;
  /** The challenge rating as printed ("1/4"), the note that stands in for it, or "—" (IM12). */
  challenge: string;
  speed: number;
  abilities: AbilityRecord<number>;
  /** Proficiency bonus (companion context of the information slider). */
  proficiency: number;
  /** Initiative modifier. */
  initiative: number;
  /** "Medium beast, unaligned": size, creature type and alignment. */
  build: string;
  flySpeed: number;
  climbSpeed: number;
  swimSpeed: number;
  burrowSpeed: number;
  skills: CompanionSkill[];
  passivePerception: number;
  /** The six saving throws, STR to CHA (`name` is the ability, `ability` its abbreviation). */
  saves: CompanionSkill[];
  /** Special senses as printed ("Darkvision 60 ft."); empty when the creature has none. */
  senses: string;
  /** Languages as printed ("—" when the creature has none). */
  languages: string;
  /** Damage and condition lines ("Damage Resistances": "Poison"), in stat block order. */
  defenses: CompanionFeature[];
  /** Creature, feature-granted, and user-authored traits in display order. */
  traits: CompanionFeature[];
  /** Traits granted by active class, subclass, feat, or other content features. */
  grantedTraits?: CompanionFeature[];
  actions: CompanionFeature[];
  bonusActions?: CompanionFeature[];
  reactions: CompanionFeature[];
  play?: CompanionPlay;
  notes: string;
  /** Traits the user wrote (also at the end of `traits`). */
  customTraits: CompanionFeature[];
  /** Bonuses the user set; already included in armorClass, hp and speed. */
  armorClassBonus: number;
  hitPointsBonus: number;
  speedBonus: number;
}

/** `updateCompanion` patch. Limits: names 60 characters, at most 30 traits (text 2000), notes 4000, bonuses -99..99. */
export interface CompanionPatch {
  selectImprovement?: { groupId: string; optionId: string; selected: boolean };
  rechargeResource?: { resourceId: string; roll: number };
  spendResource?: { resourceId: string; cost: number };
  castSpell?: CompanionCast;
  play?: CompanionPlay;
  name?: string;
  portrait?: string | null;
  notes?: string;
  traits?: CompanionFeature[];
  armorClassBonus?: number;
  hitPointsBonus?: number;
  speedBonus?: number;
  /** Added companions only: a `companion` or `monster` element id, or null for none. */
  creatureId?: string | null;
}

/** One companion skill or saving throw line. */
export interface CompanionSkill {
  name: string;
  /** Key ability abbreviation (DEX). */
  ability: string;
  bonus: number;
}

/** Structured effect payload attached to a companion trait. Supported kinds are applied by the companion runtime. */
export type CompanionTraitEffect = Record<string, unknown>;

export interface CompanionFeature {
  name: string;
  text: string;
  /** Origin identifier, such as a creature trait or class feature. */
  source?: string;
  /** Structured mechanical effects; absent for descriptive-only traits. */
  effects?: CompanionTraitEffect[];
}

/* ---------- Snapshot ---------- */

export interface CharacterSnapshot {
  id: string;
  name: string;
  ruleset: Ruleset;
  portrait: string | null;
  group: string;
  favorite: boolean;
  /** The linked Obsidian vault note, vault-relative (B-222); null = none. */
  vaultNote: string | null;
  /** Unsaved changes. */
  dirty: boolean;
  /** Display-only path of the character file (empty when unsaved). Never sent back to a command. */
  displayPath: string;
  level: LevelState;
  abilities: AbilityState;
  stats: CharacterStats;
  slots: SelectionSlot[];
  progress: SelectionProgress;
  spellcasting: SpellcastingState;
  inventory: InventoryState;
  details: CharacterDetails;
  /** The Manage alignment and deity lists (B-191). Alignment and deity in `details` are the chosen elements, else custom text. */
  detailChoices: DetailChoices;
  attacks: Attack[];
  /** The granted companion, else the first one added (what one-companion views read). */
  companion: CompanionState | null;
  /** Every companion: the granted one first, then the ones added by hand (GitHub #13). */
  companions: CompanionState[];
  options: CharacterOptions;
  availableOptions: OptionDef[];
  /** Enabled source ids; null = no restriction. */
  sourceRestrictions: string[] | null;
  /** Informational diagnostics (e.g. legacy divergences on import). */
  notices: string[];
  /** Content the file names that was not found on import (still missing after the last re-check): what the import notice counts (GitHub #37). */
  missingContent: MissingContentItem[];
  /** Resources, toggles, defences, senses, notes, Wild Shape, packages, compatibility, features. */
  play: PlayState;
  /** B3 (GitHub #35): feats, spells, languages and proficiencies added in the builder; their lines are not in `inventory`. */
  addedPicks: AddedPick[];
}

/** B3: the kinds of extra the builder's Add actions add. */
export type AddedKind = "feat" | "spell" | "language" | "proficiency";

/** B3: a pick added in the builder for an extra the DM grants. */
export interface AddedPick {
  /** The line that holds it (what `removePick` names). */
  inventoryId: string;
  kind: AddedKind;
  elementId: string;
  name: string;
  sourceName: string;
  /** The spellcasting class (its name) a spell was added to. */
  spellcasting: string | null;
  /** Registered; false while it is kept but withheld (prerequisites not met, the house rule off). */
  applied: boolean;
  /** Applies only because "Ignore feat prerequisites" is on. */
  prerequisitesUnmet: boolean;
}

/** B3: one row of an Add dialog. */
export interface AddPickOption {
  id: string;
  name: string;
  sourceName: string;
  /** Prerequisite text, empty for none. */
  prerequisite: string;
  /** Spell level (spells; 0 = cantrip). */
  level: number | null;
  /** Proficiency group: Skill, Saving Throw, Armor, Weapon, Tool or Other. */
  group: string | null;
  /** The character meets its prerequisites; false rows appear only under "Ignore feat prerequisites". */
  qualifies: boolean;
}

/** One foreign-edition element registered on a character. */
export interface CompatEntry {
  element: ElementRef;
  from: Ruleset;
  /** The adapter changed the element. */
  converted: boolean;
  notes: string[];
}

/** `get_compatibility_report`: foreign-edition content in use and whether strict mode is on. */
export interface CompatibilityReport {
  /** New picks show same-edition content only. */
  strict: boolean;
  entries: CompatEntry[];
}

export interface RulesetProfile {
  id: Ruleset;
  label: string;
  srdSource: string;
  terminology: { species: string; armorTraining: string; inspiration: string };
  abilityMethods: AbilityMethod[];
  abilityCap: number;
  pointBuyBudget: number;
  weaponMastery: boolean;
  originFeats: boolean;
  backgroundAsi: boolean;
}

export interface MissingContentItem {
  id: string;
  /** Element type ("Class Feature", "Spell", ...); empty when the file did not say. */
  type: string;
  name: string;
  /** Where the file referenced it: option, selection, inventory, dependency, ... */
  context: string;
  /** Source book guessed from the id ("WOTC PHB"); may be empty. */
  source: string;
}

export interface UnmappedSlotItem {
  owner: string;
  type: string;
  name: string;
  chosen: string;
  reason: string;
}

export interface ImportReport {
  summary: CharacterSummary;
  /** LegacyDivergence diagnostics. */
  divergences: string[];
  warnings: string[];
  /** Referenced content that is not installed. */
  missingContent: MissingContentItem[];
  /** Selections that could not be placed; kept on the character for a re-check. */
  unmappedSlots: UnmappedSlotItem[];
  invalidSelections: string[];
  selectionsImported: number;
}

export interface RecheckEntry {
  characterId: string;
  name: string;
  resolved: number;
  stillMissing: MissingContentItem[];
  stillUnmapped: UnmappedSlotItem[];
}

export interface RecheckReport {
  /** Characters that had something outstanding and were looked at. */
  checked: number;
  /** Characters that picked up content. */
  updated: RecheckEntry[];
  /** Characters that still have missing content. */
  outstanding: RecheckEntry[];
}

/** A resource of an item whose maximum is rolled on dice (e.g. `1d8+1` charges). */
export interface RolledCharges {
  /** The `resourceId` argument of `setRolledMax` / `rerollMax`. */
  resourceId: string;
  name: string;
  /** The dice as printed (`1d8+1`). */
  dice: string;
  /** The maximum in use: the stored roll, or the average (rounded down) while none is stored. */
  value: number;
  /** A roll or an entered value is stored; false = the average is shown. */
  rolled: boolean;
  /** Lowest and highest maximum the dice can give. */
  min: number;
  max: number;
}
