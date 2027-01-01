/**
 * Backend contract between the Borealis UI and the Rust/Tauri side.
 *
 * Design rules:
 *  - Coarse-grained: every character mutation returns the full new `CharacterSnapshot`.
 *  - Each method maps to exactly one Tauri command (snake_case, see `COMMANDS`).
 *    The method's argument object is the invoke payload: its top-level keys are the command's
 *    named parameters (Tauri maps camelCase keys to snake_case Rust parameters).
 *  - Failures reject with an `ApiError`.
 *  - Streaming / push data uses `subscribe` (Tauri events, see `EVENTS`).
 */
import type {
  ClassCounts,
  AbilityKey,
  PlayTrackerReset,
  BundleExport,
  BundlePreview,
  BundleShare,
  LinkDevice,
  LinkSelection,
  LinkStatus,
  LinkSummary,
  AbilityMethod,
  AddedKind,
  AddPickOption,
  AiEvent,
  AiHostStatus,
  AiInstallConsent,
  AiLoginHelp,
  AiSetupEvent,
  AiSetupProviderId,
  AiSetupStatus,
  AiMessage,
  AiMode,
  AiStatus,
  AiTaskHandle,
  AiTaskRequest,
  OptionDef,
  AppSettings,
  SettingsPatch,
  AppInstallProgress,
  AppUpdateStatus,
  AppFolder,
  ClearCachesResult,
  ContentUpdateStatus,
  DataDirs,
  PortraitLibrary,
  AppLifecycle,
  VaultAttachment,
  VaultBacklink,
  VaultChange,
  VaultDeleteStatus,
  VaultNote,
  VaultRenameDone,
  VaultRenamePlan,
  VaultSave,
  VaultSearchHit,
  VaultTag,
  VaultTree,
  SecondaryContentResult,
  FileDrop,
  ImportFileInput,
  PickPurpose,
  PickedPath,
  CharacterDetails,
  CharacterOptions,
  CharacterSnapshot,
  CharacterSummary,
  CoinKey,
  CompanionPatch,
  CompendiumFacets,
  CompendiumQuery,
  SearchHit,
  SearchIndexStatus,
  SemanticDownload,
  SemanticIndexing,
  SemanticLicense,
  SemanticStatus,
  SearchPassage,
  SearchQuery,
  ContentIndex,
  ContentPack,
  ContentProgress,
  FiveToolsImportReport,
  FiveToolsUrl,
  FiveToolsUrlUpdate,
  ImportDraft,
  ImportEvent,
  ImportFinalizeRequest,
  ImportReportPreview,
  ImportReportRequest,
  ImportReportSent,
  ImportStartRequest,
  FiveToolsImportRequest,
  FiveToolsScan,
  ContentSource,
  ElementDetail,
  ElementSummary,
  EquipRequest,
  ExportResult,
  ImportPackRequest,
  ImportPackResult,
  ImportPreview,
  OpenedFile,
  PreviewImportRequest,
  ImportReport,
  RecheckReport,
  InventoryItem,
  ItemCategory,
  ItemQuery,
  ItemSummary,
  NewCharacterRequest,
  Page,
  RestrictionPreview,
  CompatibilityReport,
  RulesetProfile,
  SheetOptions,
  SheetPreview,
  SheetShare,
  SheetPaper,
  AdaptSwapRequest,
  BetterArrangementRequest,
  ComposedPreview,
  ComposePreviewRequest,
  DesignInfo,
  DesignSummary,
  LayoutCatalogue,
  LayoutConflict,
  LayoutImportResult,
  LayoutList,
  LayoutSaved,
  SheetLayout,
  SwapDirection,
  SwapOutcome,
  StatTrace,
  Ruleset,
  BookRuleset,
  Unsubscribe,
  UpdateIndexesResult,
  ValidationReport,
  Attack,
  ConversionApplied,
  ConversionPreview,
  HomebrewBlockSpec,
  HomebrewBulkPatch,
  HomebrewBulkResult,
  HomebrewCharacterRef,
  HomebrewDeleteResult,
  HomebrewDraftSummary,
  HomebrewDraftView,
  HomebrewElementRef,
  HomebrewElementSummary,
  HomebrewExportResult,
  HomebrewForm,
  HomebrewKindDescriptor,
  HomebrewKindId,
  HomebrewPackPatch,
  HomebrewPackRequest,
  HomebrewPageRequest,
  HomebrewPickerFilters,
  HomebrewPickerRow,
  HomebrewPickerTarget,
  HomebrewProblem,
  HomebrewSaveResult,
  HomebrewSpellListView,
  HomebrewKeptChecks,
  HomebrewStatGroup,
  HomebrewTrialChange,
  HomebrewTrialSetup,
  HomebrewTrialView,
} from "./types";

export * from "./types";

type Cid = { characterId: string };

export interface SlotOptionsArgs extends Cid {
  slotId: string;
  query?: string;
  limit?: number;
  offset?: number;
}
/** One offered option of a slot; also one version of a grouped row (B-55). */
export interface SlotOptionBase extends ElementSummary {
  /** Present when the option is shown but not choosable (e.g. unmet prerequisite). */
  disabledReason?: string;
  /** Present when the option comes from the other edition (a 2014 subclass on a 2024 class): the edition it was written for. */
  edition?: Ruleset;
  /** R6: present (true) when the edition adapter changed this other-edition option (the "converted" tag). */
  converted?: boolean;
  /** R6: the adapter's notes on an other-edition option (what it changed, or "used as written"). */
  editionNotes?: string[];
  /** B-55: present (true) when the element comes from bundled content (the SRD packs); orders the default version. */
  bundled?: boolean;
  /** HR3 (GitHub #24): present (true) when only a prerequisite house rule offers the option ("prerequisites not met"). */
  prerequisitesUnmet?: boolean;
  /** Point cost in the slot's shared selection budget, when applicable. */
  selectionCost?: number;
}
/** A picker row: one name (B-55, specs/version-rows-and-filters.md). Its own fields are its default version. */
export interface SlotOption extends SlotOptionBase {
  /** B-55: every offered version of this row in this slot, present only when there are two or more; versions[0] is the row's own. */
  versions?: SlotOptionBase[];
}
/** B-55: the result of switching a chosen row to another of its versions. */
export interface SwitchVersionResult {
  snapshot: CharacterSnapshot;
  /** Titles of sub-choices that did not fit the new version and need choosing again, in slot order. */
  dropped: string[];
}

/** All request/response commands. Keep in sync with `COMMANDS`. */
export interface ApiMethods {
  /* App */
  appVersion(): Promise<string>;

  /* Characters (library) */
  listCharacters(): Promise<CharacterSummary[]>;
  createCharacter(args: { request: NewCharacterRequest }): Promise<CharacterSnapshot>;
  loadCharacter(args: Cid): Promise<CharacterSnapshot>;
  getSnapshot(args: Cid): Promise<CharacterSnapshot>;
  /** Silent save to the existing path (autosave uses the same command). */
  saveCharacter(args: Cid): Promise<CharacterSnapshot>;
  /** Save As: with `name` a new library copy; without, the backend's native save dialog picks a `.json` file (desktop). */
  saveCharacterAs(args: Cid & { name?: string }): Promise<CharacterSnapshot>;
  closeCharacter(args: Cid & { discard: boolean }): Promise<void>;
  deleteCharacter(args: Cid): Promise<void>;
  duplicateCharacter(args: Cid): Promise<CharacterSummary>;
  updateCharacterMeta(
    args: Cid & { name?: string; group?: string; favorite?: boolean },
  ): Promise<CharacterSnapshot>;
  setPortrait(args: Cid & { dataUrl: string | null }): Promise<CharacterSnapshot>;
  /** Import a legacy `.dnd5e` (or native JSON) file from bytes. */
  importCharacter(args: { fileName: string; contentBase64: string }): Promise<ImportReport>;
  /** Retry imported characters' missing content against what is installed now (also runs after every content install). */
  recheckMissingContent(): Promise<RecheckReport>;
  exportCharacter(args: Cid): Promise<ExportResult>;

  /* Builder: selections */
  getSlotOptions(args: SlotOptionsArgs): Promise<Page<SlotOption>>;
  applySelection(args: Cid & { slotId: string; elementId: string }): Promise<CharacterSnapshot>;
  clearSelection(args: Cid & { slotId: string }): Promise<CharacterSnapshot>;
  /** B-55: switch the slot's current pick to another version of the same row, keeping sub-choices that still fit. */
  switchVersion(args: Cid & { slotId: string; elementId: string }): Promise<SwitchVersionResult>;
  replaceSpell(args: Cid & { slotId: string }): Promise<CharacterSnapshot>;

  /* Builder: levels */
  setXp(args: Cid & { xp: number }): Promise<CharacterSnapshot>;
  levelUp(args: Cid & { classSlotId: string }): Promise<CharacterSnapshot>;
  levelDown(args: Cid): Promise<CharacterSnapshot>;
  addMulticlass(args: Cid): Promise<CharacterSnapshot>;
  /** B2a: move `levels` of the main class's latest levels into a new multiclass; the total level stays. `elementId` (a multiclass element) is picked in its Multiclass slot, prerequisites applying; without it the slot waits for the picker. */
  splitMulticlass(args: Cid & { levels: number; elementId?: string }): Promise<CharacterSnapshot>;
  /** B2a: give a multiclass exactly `levels` levels, moved from or back to the main class (0 removes it); the total level stays. */
  setClassLevels(args: Cid & { classSlotId: string; levels: number }): Promise<CharacterSnapshot>;
  /** `value` null: the level uses the average again. */
  setHpRoll(args: Cid & { classSlotId: string; level: number; value: number | null }): Promise<CharacterSnapshot>;

  /* Builder: abilities (backend enforces budgets) */
  setAbilityMethod(args: Cid & { method: AbilityMethod }): Promise<CharacterSnapshot>;
  setBaseScore(args: Cid & { ability: AbilityKey; value: number }): Promise<CharacterSnapshot>;
  rollAbilities(args: Cid & { ability?: AbilityKey }): Promise<CharacterSnapshot>;
  /** Assign (or swap) a standard-array value; `value: null` unassigns. */
  assignStandardArray(
    args: Cid & { ability: AbilityKey; value: number | null },
  ): Promise<CharacterSnapshot>;
  resetAbilities(args: Cid): Promise<CharacterSnapshot>;

  /* Builder: options, restrictions, ruleset */
  setCharacterOptions(args: Cid & { options: Partial<CharacterOptions> }): Promise<CharacterSnapshot>;
  previewSourceRestrictions(args: Cid & { enabledSources: string[] | null }): Promise<RestrictionPreview>;
  setSourceRestrictions(args: Cid & { enabledSources: string[] | null }): Promise<CharacterSnapshot>;
  /** `allow: null` resets to the ruleset default (strict for 2014, open for 2024). Stored picks are never dropped. */
  setAllowCrossEdition(args: Cid & { allow: boolean | null }): Promise<CharacterSnapshot>;
  getCompatibilityReport(args: Cid): Promise<CompatibilityReport>;
  getRulesetProfile(args: { ruleset: Ruleset }): Promise<RulesetProfile>;
  /** Content options (the content's `Option` elements) a new character of `ruleset` can start with; the three built-ins are not listed. */
  listCharacterOptions(args: { ruleset: Ruleset }): Promise<OptionDef[]>;
  /** Classes a new character of each edition is offered with every source on (the New Character dialog warns at 0, U14). */
  classCountsByEdition(): Promise<ClassCounts>;
  /** "Start over as 2014" (U14): a NEW character of `ruleset` with this one's name, details, options, level, ability
   * method and scores and source choices, saved and opened. The old character's file is not changed. Throws
   * `invalid_argument` for `any` or the character's own edition. */
  startOverInEdition(args: Cid & { ruleset: Ruleset }): Promise<CharacterSnapshot>;

  /* Magic */
  setSpellPrepared(
    args: Cid & { classSlotId: string; spellId: string; prepared: boolean },
  ): Promise<CharacterSnapshot>;

  /* 2024: play state and Convert to 2024. All return the full snapshot (`play` block). */
  /** What converting a 2014 character would keep, map, drop or ask for. Saves nothing. */
  previewConvertTo2024(args: Cid): Promise<ConversionPreview>;
  /** Saves the converted copy as a new character and opens it; the original is untouched. */
  applyConvertTo2024(args: Cid): Promise<ConversionApplied>;
  spendResource(args: Cid & { resourceId: string; uses?: number }): Promise<CharacterSnapshot>;
  restoreResource(args: Cid & { resourceId: string; uses?: number }): Promise<CharacterSnapshot>;
  shortRest(args: Cid): Promise<CharacterSnapshot>;
  /** Refills resources, ends toggles, exhaustion -1 (2024). */
  longRest(args: Cid): Promise<CharacterSnapshot>;
  setToggle(args: Cid & { toggleId: string; on: boolean }): Promise<CharacterSnapshot>;
  /** Switches a condition on or off (HC1): its rules apply while it is on; kept with the character, through rests. */
  setCondition(args: Cid & { conditionId: string; on: boolean }): Promise<CharacterSnapshot>;
  setExhaustion(args: Cid & { level: number }): Promise<CharacterSnapshot>;
  setHeroicInspiration(args: Cid & { has: boolean }): Promise<CharacterSnapshot>;
  /* Spell tracker (GitHub #2). Rests are shortRest/longRest. Spends and restores are relative, like spendResource. */
  /** Marks `uses` (default 1) more slots of spell level `level` used; with `pact`, Pact Magic slots (`level` ignored). */
  spendSpellSlot(args: Cid & { level: number; pact?: boolean; uses?: number }): Promise<CharacterSnapshot>;
  /** Gives back `uses` (default 1) used slots, never below none used. */
  restoreSpellSlot(args: Cid & { level: number; pact?: boolean; uses?: number }): Promise<CharacterSnapshot>;
  /** Concentrate on a known or prepared concentration spell (replaces any other); null ends concentration. */
  setConcentration(args: Cid & { spellId: string | null }): Promise<CharacterSnapshot>;
  /** Adds a custom tracker: name 1-60 characters (bidi and zero-width characters are stripped), max 1-999. */
  addTracker(args: Cid & { name: string; max: number; reset: PlayTrackerReset; countsUp?: boolean }): Promise<CharacterSnapshot>;
  /** Renames a tracker or changes its maximum (the used count is clamped), reset or direction. */
  updateTracker(args: Cid & { trackerId: string; name: string; max: number; reset: PlayTrackerReset; countsUp?: boolean }): Promise<CharacterSnapshot>;
  removeTracker(args: Cid & { trackerId: string }): Promise<CharacterSnapshot>;
  /** Marks `uses` (default 1) more pips used (gained, for a tracker that counts up). */
  spendTracker(args: Cid & { trackerId: string; uses?: number }): Promise<CharacterSnapshot>;
  /** Gives back `uses` (default 1) pips, never below none used. */
  restoreTracker(args: Cid & { trackerId: string; uses?: number }): Promise<CharacterSnapshot>;
  /* Hit points and hit dice (B-194). Damage and healing are relative; amounts are 1-9999. */
  /** Damage comes off temporary hit points first, then hit points, which stop at 0. */
  takeDamage(args: Cid & { amount: number }): Promise<CharacterSnapshot>;
  /** Healing never goes above the maximum and leaves temporary hit points alone. */
  regainHitPoints(args: Cid & { amount: number }): Promise<CharacterSnapshot>;
  /** Replaces the temporary hit points (they don't stack); 0 ends them. */
  setTempHitPoints(args: Cid & { amount: number }): Promise<CharacterSnapshot>;
  /** Spends one hit die of `classId` that rolled `roll` (1..die): heals the roll plus the Constitution modifier (2024: at least 1). */
  spendHitDie(args: Cid & { classId: string; roll: number }): Promise<CharacterSnapshot>;
  /** Gives back `uses` (default 1) spent hit dice; heals nothing. */
  restoreHitDie(args: Cid & { classId: string; uses?: number }): Promise<CharacterSnapshot>;
  /** Replaces all Weapon Mastery picks (in slot order; fewer ids leave slots open). */
  chooseWeaponMasteries(args: Cid & { weaponIds: string[] }): Promise<CharacterSnapshot>;
  setWildShapeForms(args: Cid & { formIds: string[] }): Promise<CharacterSnapshot>;
  /** Takes starting-equipment option `option` ("A", "B", ...) of a package from `play.equipmentPackages`. */
  /** `option` "none" declines the package ("I'll buy my own"): nothing is added, and an option can still be taken later. */
  chooseEquipmentPackage(args: Cid & { packageId: string; option: string }): Promise<CharacterSnapshot>;

  /* Equipment */
  /**
   * Item catalogue. With `characterId`: the items that character may use (its edition, plus another edition's items the
   * engine offers while strict mode is off, never one superseded by an equivalent; unrestricted sources). B-55 W3: one
   * entry per element; the add-item list groups same-name entries into one row.
   */
  searchItems(args: ItemQuery & { characterId?: string }): Promise<Page<ItemSummary>>;
  /** The equipment screen's categories for the character, in the classic builder's order, with row counts (one per name, B-55). */
  listItemCategories(args: Cid): Promise<ItemCategory[]>;
  /** The base items a generic magic weapon or armor can be added on, by name (the classic builder's second list); empty when it needs none. */
  listBaseItems(args: Cid & { itemId: string }): Promise<ItemSummary[]>;
  addItem(args: Cid & { itemId: string; quantity: number; buy: boolean; baseItemId?: string }): Promise<CharacterSnapshot>;
  removeItem(args: Cid & { inventoryId: string; all: boolean }): Promise<CharacterSnapshot>;
  equipItem(args: Cid & { inventoryId: string; slot: EquipRequest }): Promise<CharacterSnapshot>;
  unequipItem(args: Cid & { inventoryId: string }): Promise<CharacterSnapshot>;
  /** U12: switch "Override requirements" on a line (per item, saved with the character). */
  setItemRequirementsOverride(args: Cid & { inventoryId: string; on: boolean }): Promise<CharacterSnapshot>;
  /**
   * B3 (GitHub #35): what the builder's Add action of `kind` offers (a spell: for the spellcasting class named
   * `spellcasting`, its `className`). Only options the character qualifies for, unless the "Ignore feat prerequisites"
   * house rule is on: then every installed option, the others with `qualifies: false`.
   */
  listAddedPickOptions(args: Cid & { kind: AddedKind; spellcasting?: string }): Promise<AddPickOption[]>;
  /** B3: add an extra the DM grants (listed in `addedPicks`, never in the inventory). */
  addPick(args: Cid & { kind: AddedKind; elementId: string; spellcasting?: string }): Promise<CharacterSnapshot>;
  /** B3: remove an added pick (its `inventoryId`). */
  removePick(args: Cid & { inventoryId: string }): Promise<CharacterSnapshot>;
  setAttuned(args: Cid & { inventoryId: string; attuned: boolean }): Promise<CharacterSnapshot>;
  /** Aurora's "Add to Attacks & Spellcasting" (GitHub #28): the weapon's row stays in the attacks while it is not held; `removeAttack` takes it off again. */
  addToAttacks(args: Cid & { inventoryId: string }): Promise<CharacterSnapshot>;
  /** Enter the maximum of a dice-valued charge resource (`InventoryItem.rolledCharges`); refused outside min..max. */
  setRolledMax(args: Cid & { inventoryId: string; resourceId: string; value: number }): Promise<CharacterSnapshot>;
  /** Roll that maximum again. */
  rerollMax(args: Cid & { inventoryId: string; resourceId: string }): Promise<CharacterSnapshot>;
  storeItem(args: Cid & { inventoryId: string; storage: 0 | 1 | 2 }): Promise<CharacterSnapshot>;
  moveItem(args: Cid & { inventoryId: string; direction: "up" | "down" }): Promise<CharacterSnapshot>;
  /** GitHub #143: puts the inventory lines in this order, which names every listed line once. The sheet prints it. */
  reorderItems(args: Cid & { inventoryIds: string[] }): Promise<CharacterSnapshot>;
  updateItemDetails(
    args: Cid & {
      inventoryId: string;
      patch: Partial<Pick<InventoryItem, "displayName" | "notes" | "listInInventory" | "showCard">>;
    },
  ): Promise<CharacterSnapshot>;
  extractPack(args: Cid & { inventoryId: string }): Promise<CharacterSnapshot>;
  adjustCoins(args: Cid & { coin: CoinKey; delta: number }): Promise<CharacterSnapshot>;
  /** Set one coin's count to a typed amount (GitHub #82): a whole number from 0 to 1,000,000,000; the other coins stay. */
  setCoins(args: Cid & { coin: CoinKey; amount: number }): Promise<CharacterSnapshot>;
  convertCoins(args: Cid & { to: CoinKey }): Promise<CharacterSnapshot>;
  setStorageNames(args: Cid & { names: [string, string] }): Promise<CharacterSnapshot>;

  /* Explain: the deterministic provenance trace of one statistic */
  explainStat(args: Cid & { stat: string }): Promise<StatTrace>;

  /* Manage */
  updateDetails(args: Cid & { patch: Partial<CharacterDetails> }): Promise<CharacterSnapshot>;
  upsertAttack(args: Cid & { attack: Omit<Attack, "id"> & { id?: string; asCard?: boolean } }): Promise<CharacterSnapshot>;
  removeAttack(args: Cid & { attackId: string }): Promise<CharacterSnapshot>;
  moveAttack(args: Cid & { attackId: string; direction: "up" | "down" }): Promise<CharacterSnapshot>;
  /** Change a companion; without `companionId` the granted one (`creatureId` applies to added companions only). */
  updateCompanion(args: Cid & { companionId?: string; patch: CompanionPatch }): Promise<CharacterSnapshot>;
  /** Add a companion by hand: a `companion` or `monster` element (or none) and an optional name (GitHub #13). */
  addCompanion(args: Cid & { creatureId?: string | null; name?: string }): Promise<CharacterSnapshot>;
  /** Remove a companion added by hand (`requirement_failed` for the granted one). */
  removeCompanion(args: Cid & { companionId: string }): Promise<CharacterSnapshot>;

  /* Sheet */
  renderSheet(args: Cid & { options?: SheetOptions }): Promise<SheetPreview>;
  /** Save Character Sheet. Desktop: the save dialog (`path` set; neither path nor bytes when cancelled). Phones (B-148): the
   * system save picker; `path` names where the file went (Android then opens it in the PDF viewer), nothing when cancelled.
   * The browser mock answers the bytes to download. */
  exportSheet(args: Cid & { options?: SheetOptions }): Promise<ExportResult>;
  /** Phones (TV2, B-144): open the system share sheet with the sheet PDF. Android opens it from the backend (`shared` true);
   * elsewhere `shared` is false and the bytes come back (`dataBase64`) for the web view's share sheet. */
  shareSheet(args: Cid & { options?: SheetOptions }): Promise<SheetShare>;

  /* Sheet layouts and designs (#87) */
  /** The block catalogue: kinds, arrangements with comfortable sizes, grid constants (§6). */
  layoutCatalogue(): Promise<LayoutCatalogue>;
  /** Built-ins, then the user's layouts (`sheet-layouts/`), with thumbnails, the default and the Classic switch. */
  listLayouts(): Promise<LayoutList>;
  /** One layout. `builtin:borealis` resolves to the 2014 or 2024 layout by the character's edition (2024 without one). */
  readLayout(args: { layoutId: string; characterId?: string }): Promise<SheetLayout>;
  /** Save a layout. A built-in (or `saveAs`) saves as a copy with a new id; a built-in copy is named "<name> (edited)" unless
   * renamed, and keeps `style`. `invalid_argument` when the layout breaks the grid rules. */
  saveLayout(args: { layout: SheetLayout; saveAs?: boolean }): Promise<LayoutSaved>;
  /** Import a `.sheet-layout.json` (§8 checks). Same id as an existing layout: `status: "conflict"` and nothing written, unless
   * `onConflict` says Replace or Keep both. Offending blocks are taken off (`unplaced`). */
  importLayout(args: { bytesBase64: string; fileName?: string; onConflict?: LayoutConflict }): Promise<LayoutImportResult>;
  /** Export `<name>.sheet-layout.json`: desktop save dialog (`path`), phones the bytes for the share sheet. The editor sends
   * its draft as `layout`, so the file holds what it shows, unsaved changes included (checked like a save). */
  exportLayout(args: { layoutId: string; layout?: SheetLayout }): Promise<ExportResult>;
  /** Phones (§12; user, 2026-12-13): share `<name>.sheet-layout.json` of a layout as the Layout & design screen shows it
   * (Borealis in the character's edition), named as Export names it. Android opens the system share sheet from the backend
   * (`shared`); elsewhere the bytes come back for the web view's share sheet. */
  shareLayout(args: { layoutId: string; characterId?: string }): Promise<SheetShare>;
  /** Delete a user layout (built-ins are read-only). The default falls back to Borealis when it is deleted. */
  deleteLayout(args: { layoutId: string }): Promise<LayoutList>;
  /** Make a layout the app-wide default; the Classic switch follows (§10.1). */
  setDefaultLayout(args: { layoutId: string }): Promise<LayoutList>;
  /** The Classic switch (§10.1): on remembers the default and picks the newest Classic-style user layout, else the built-in. */
  setClassic(args: { on: boolean }): Promise<LayoutList>;
  /** Designs for the pickers: general, then each class followed by its expansions. */
  listDesigns(): Promise<DesignSummary[]>;
  /** A character's design: "auto", "borealis" or a design id. */
  setCharacterDesign(args: Cid & { design: string }): Promise<CharacterSnapshot>;
  /** A character's art amount (0-100); null = follow the app default. */
  setCharacterArt(args: Cid & { amount: number | null }): Promise<CharacterSnapshot>;
  /** The character's resolved design, why, its art amount and the ink-use hint. `amount` / `ink` / `paper` override the
   * character's amount, the Ink setting and the paper (live slider). */
  designInfo(args: Cid & { amount?: number; ink?: boolean; paper?: SheetPaper }): Promise<DesignInfo>;
  /** The editor canvas: per-page HTML and a report per block (§13). */
  composePreview(args: ComposePreviewRequest): Promise<ComposedPreview>;
  /** Swap two blocks of one page (§11.2): rectangles exchanged exactly, each block adapted for this character. */
  adaptSwap(args: AdaptSwapRequest): Promise<SwapOutcome>;
  /** The arrangement the block fits better in, by the swap's own measure (§11.2.3, §11.2.8): the arrangement menu marks it.
   * Null when the block fits at its base size or its arrangement is already the best. */
  betterArrangement(args: BetterArrangementRequest): Promise<string | null>;
  /** The block Alt+arrow swaps with (§11.2.7): nearest gap, then largest overlap, then reading order; null when none. */
  nearestNeighbour(args: { layout: SheetLayout; page: number; block: string; direction: SwapDirection }): Promise<string | null>;

  /* Compendium */
  searchCompendium(args: { query: CompendiumQuery }): Promise<Page<ElementSummary>>;
  getElement(args: { elementId: string }): Promise<ElementDetail>;
  compendiumFacets(): Promise<CompendiumFacets>;
  /** Keyword search over Rules, Lore or both (local-search-spec.md section 11). */
  search(args: { request: SearchQuery }): Promise<Page<SearchHit>>;
  searchIndexStatus(): Promise<SearchIndexStatus>;
  /** The rules-text section behind a `rules:` hit. */
  getSearchPassage(args: { docKey: string }): Promise<SearchPassage>;

  /* Semantic search model (Settings > Search, S3.2). Progress streams on `semantic:download`. */
  /** Tier, file, consent text and download state; reads the device only, never the network. */
  semanticStatus(): Promise<SemanticStatus>;
  /** The user accepted the consent dialog (or pressed Resume): download this device's file and turn semantic search on.
   * Throws `requirement_failed` when the device has no file or no URL serves it yet. */
  semanticDownloadStart(): Promise<SemanticStatus>;
  /** Pause; the partial is kept and Resume continues where it stopped. */
  semanticDownloadPause(): Promise<SemanticStatus>;
  /** Cancel: the partial is deleted and semantic search turns off. */
  semanticDownloadCancel(): Promise<SemanticStatus>;
  /** "Delete model and semantic indexes": model files and vectors go, keyword indexes stay, semantic search turns off. */
  semanticDeleteModel(): Promise<SemanticStatus>;
  /** The model's licence and NOTICE (Settings > About). */
  semanticModelLicense(): Promise<SemanticLicense>;

  /* Content */
  listPacks(): Promise<ContentPack[]>;
  importPack(args: { request: ImportPackRequest }): Promise<ImportPackResult>;
  /** Convert files or a picked folder without installing; `installImportPreview` then installs exactly that result. */
  previewImportPack(args: { request: PreviewImportRequest }): Promise<ImportPreview>;
  /** `editions` (IM14): the edition the user chose for books of the set, by book name; stored as each book's choice. */
  /** `asCopy` (spec 14.2): a homebrew pack file (`ImportPreview.homebrew`) installs as a copy, with a new code and ids. */
  installImportPreview(args: { previewId: string; editions?: Record<string, BookRuleset> | null; asCopy?: boolean }): Promise<ImportPackResult>;
  cancelImportPreview(args: { previewId: string }): Promise<void>;
  /** Files the OS opened with the app (macOS/iOS/Android "open with" / share), oldest first. */
  takeOpenedFiles(): Promise<OpenedFile[]>;
  setPackEnabled(args: { packId: string; enabled: boolean }): Promise<ContentPack[]>;
  removePack(args: { packId: string }): Promise<ContentPack[]>;
  listSources(): Promise<ContentSource[]>;
  /** IM14: set an imported book's edition (2014 or 2024) and reload content. Characters already using the book keep its
   * content; new picks follow the edition. Refuses bundled books (`invalid_argument`) and unknown ones (`not_found`). */
  setSourceEdition(args: { sourceId: string; edition: BookRuleset }): Promise<ContentSource[]>;
  listIndexes(): Promise<ContentIndex[]>;
  addIndex(args: { url: string }): Promise<ContentIndex[]>;
  removeIndex(args: { url: string }): Promise<ContentIndex[]>;
  updateIndexes(): Promise<UpdateIndexesResult>;
  clearDownloadedContent(): Promise<ContentPack[]>;
  /** Read-only scan of the user's own 5etools `data/` folder; lists the source books found. */
  scan5etoolsFolder(args: { folder: string }): Promise<FiveToolsScan>;
  /** Unpack a `.zip` of the user's 5etools `data/` folder (phones have no folder picker; desktop accepts it too). Returns a `5etools-folder` token for `scan5etoolsFolder` and `import5etools`. */
  stage5etoolsZip(args: { file: ImportFileInput }): Promise<PickedPath>;
  /** Stage 5etools-format homebrew `.json` files (several at once, optionally beside one `.zip` of a `data/` folder they build on). A file that is not 5etools-format JSON is refused with a reason. Returns a `5etools-folder` token for `scan5etoolsFolder` and `import5etools`. */
  stage5etoolsFiles(args: { files: ImportFileInput[] }): Promise<PickedPath>;
  /** Download the 5etools `data/` folder at an address the user pasted (a GitHub repository or any https:// folder address; none ships with the app). Emits `import5etools:progress` while downloading. Returns a `5etools-folder` token for `scan5etoolsFolder` and `import5etools`; importing from it remembers the address. */
  stage5etoolsUrl(args: { url: string }): Promise<PickedPath>;
  /** Addresses 5etools data was imported from. */
  list5etoolsUrls(): Promise<FiveToolsUrl[]>;
  /** Forget an address; its packs stay installed. */
  remove5etoolsUrl(args: { url: string }): Promise<FiveToolsUrl[]>;
  /** Check an address and re-import the same books only when it changed. */
  update5etoolsUrl(args: { url: string }): Promise<FiveToolsUrlUpdate>;
  /** Convert the chosen books and install the packs; emits `content:progress`. */
  import5etools(args: { request: FiveToolsImportRequest }): Promise<FiveToolsImportReport>;

  /* Settings */
  getSettings(): Promise<AppSettings>;
  /** `ai.overridePath` can only be resent unchanged or cleared (null) here; see `setAiOverride`. */
  saveSettings(args: { patch: SettingsPatch }): Promise<AppSettings>;

  /* Native pickers, opened by the backend; `[]` when cancelled. `startDir` only positions the dialog. */
  pickPath(args: { purpose: PickPurpose; startDir?: string }): Promise<PickedPath[]>;
  /** Read `character-file` picks or `dropped-file` tokens (from `files:dropped`); each token works once. */
  takePickedFiles(args: { purpose: PickPurpose; tokens: string[] }): Promise<OpenedFile[]>;
  /** Use an `ai-override` pick as the AI program after validation and a native confirmation; a declined confirmation returns the settings unchanged. */
  setAiOverride(args: { token: string }): Promise<AppSettings>;

  /* Settings > DATA FILES and the classic builder's deferred apply (Save = `saveSettings` with the full form, Cancel = `getSettings`). */
  /** Current documents / characters / secondary folders (display only). */
  getDataDirs(): Promise<DataDirs>;
  /** Use a `documents-dir` pick; omit `token` to go back to the default folder. Existing characters are not moved. */
  setDocumentsDir(args: { token?: string }): Promise<DataDirs>;
  /** Use a `portrait-library-dir` pick as the portrait library (GitHub #32); omit `token` for no library. */
  setPortraitLibraryDir(args: { token?: string }): Promise<DataDirs>;
  /** The portraits gallery's library images (names only). The webview never reads the folder itself. */
  listPortraitLibrary(): Promise<PortraitLibrary>;
  /** One library image as a `data:` URL (pass it to `setPortrait` to use it); `id` from `listPortraitLibrary`. */
  portraitLibraryImage(args: { id: string }): Promise<string>;
  /** Use a `vault-dir` pick as the Obsidian vault (GitHub #15); omit `token` for no vault. Any folder works. */
  setVaultDir(args: { token?: string }): Promise<DataDirs>;

  /* The notes view (GitHub #15): one Obsidian vault opened in place. Paths are vault-relative; the backend checks each one. */
  /** The vault, its `.obsidian/app.json` options and its folder tree (empty without a vault or while it is unavailable). */
  vaultTree(): Promise<VaultTree>;
  /** A note or text file as it is on disk (line endings as in the file). */
  vaultRead(args: { path: string }): Promise<VaultNote>;
  /** Save the user's edit (LF text is fine: the note keeps its line ending and BOM). Writes only while the file still hashes to
   * `baseHash`; omit it to create the note. A conflict or a missing file writes nothing. */
  vaultSave(args: { path: string; text: string; baseHash?: string }): Promise<VaultSave>;
  /** Create a note: `name` may be a path (from an unresolved link); without `folder` it goes where `.obsidian/app.json` says. */
  vaultCreateNote(args: { name?: string; from?: string; folder?: string }): Promise<VaultNote>;
  /** Link the character to a note of the open vault (B-222), or unlink it with `null`. Refused for a path outside the vault,
   * a missing file or a file that is not a note. */
  setCharacterNote(args: Cid & { path: string | null }): Promise<CharacterSnapshot>;
  /** Create `Characters/<Name>.md` (numbered " 2", " 3"... when taken; nothing is replaced) with front matter filled from the
   * character and the headings Backstory, Notes and Sessions, and link it (B-222). */
  vaultCreateCharacterNote(args: Cid): Promise<CharacterSnapshot>;
  /** Delete a file to the OS trash; `permanent` only after the user agreed because there is no trash. */
  vaultDelete(args: { path: string; permanent: boolean }): Promise<VaultDeleteStatus>;
  /** What renaming `path` to `newName` (no extension) would change in the links to it. */
  vaultRenamePreview(args: { path: string; newName: string }): Promise<VaultRenamePlan>;
  /** Rename in the same folder; `updateLinks` (only when the user confirmed) rewrites the links to it. */
  vaultRename(args: { path: string; newName: string; updateLinks: boolean }): Promise<VaultRenameDone>;
  /** The file each link target written in `from` opens; null = unresolved. */
  vaultResolve(args: { from: string; targets: string[] }): Promise<(string | null)[]>;
  vaultBacklinks(args: { path: string }): Promise<VaultBacklink[]>;
  vaultTags(): Promise<VaultTag[]>;
  /** Search note names and text, or (with `tag`) list the notes that have it. */
  vaultSearch(args: { query: string; tag?: string }): Promise<VaultSearchHit[]>;
  /** A vault image as a `data:` URL. */
  vaultImage(args: { path: string }): Promise<string>;
  /** The link to insert in `from` for the vault file `to`, written as `.obsidian/app.json` says. */
  vaultLinkText(args: { from: string; to: string; embed: boolean }): Promise<string>;
  /** Copy a `vault-attachment` pick into the attachment folder for `from`; returns the link to insert. */
  vaultAttach(args: { token: string; from: string }): Promise<VaultAttachment>;
  /** Desktop: watch the vault for changes other apps make (`vault:changed`), or stop. */
  vaultWatch(args: { enabled: boolean }): Promise<void>;
  /** Open a web link from a note (http, https, mailto only) in the system browser. */
  vaultOpenUrl(args: { url: string }): Promise<void>;
  /** Link a `secondary-content-dir` pick and load its .xml/.json files as `sec-*` user packs (hot-reload). */
  setSecondaryContentDir(args: { token: string }): Promise<SecondaryContentResult>;
  /** Classic builder "UNLINK SECONDARY DIRECTORY": forget the folder and remove its packs (hot-reload). */
  unlinkSecondaryContentDir(): Promise<SecondaryContentResult>;
  /** Classic builder "Restore Defaults": reset and save at once (AI, default ruleset, autosave and every folder are kept). */
  restoreDefaultSettings(): Promise<AppSettings>;
  /** Classic builder "Clear News Articles Cache" mapped to Borealis's caches (scratch folders, AI temp folders, index check results). Immediate, no Save needed. */
  clearCaches(): Promise<ClearCachesResult>;
  /** Outcome of the automatic content update at startup. */
  contentUpdateStatus(): Promise<ContentUpdateStatus>;
  /** Outcome of the startup "new version available" check (`unsupported` on phones, where the UI asks GitHub itself). */
  appUpdateStatus(): Promise<AppUpdateStatus>;
  /** "Check now": ask GitHub for the latest Borealis version right away (desktop; `unsupported` on phones). */
  checkAppUpdate(): Promise<AppUpdateStatus>;
  /** Install and restart (#25, UP2): only when `AppUpdateStatus.updateMethod` is "install". The backend downloads the
   * version the notice showed, checks its signature, installs it and restarts (the call then never answers).
   * Progress arrives on `appinstall:progress`. Fails with `requirement_failed` or `io_error` and a message to show. */
  installAppUpdate(): Promise<void>;
  /** Open the official download page in the default browser (desktop; phones fail and the UI opens it). */
  openDownloadPage(): Promise<void>;
  /** Open one of the app's fixed web pages (Help menu, globe, download page; `lib/links.ts`) in the system browser on
   * every platform (U15). Any other address is refused with `invalid_argument`. */
  openLink(args: { url: string }): Promise<void>;
  /** Open an app-owned folder in the OS file manager. The backend resolves the path; the UI never sends one. */
  openAppFolder(args: { folder: AppFolder }): Promise<void>;
  /** The newest log lines (home folder shown as `~`), for sharing from a phone, which has no folder to open. */
  getRecentLogs(): Promise<string>;
  /** Android (no Web Share in its web view): send the newest log lines to the system share sheet as a file. Elsewhere it fails with "not available". */
  shareLogs(): Promise<void>;
  /** Restart the application so new content loads. */
  restartApp(): Promise<void>;
  /** B-48 O13: whether the system setting lets the app play light haptics (Android's touch feedback; always on iOS, never on desktop). */
  hapticsEnabled(): Promise<boolean>;
  /** Debug builds only (S5 acceptance): per-type counts and digests of the loaded content and of 12 fixed characters built from it. Release builds have no such command. */
  acceptanceDigest(): Promise<Record<string, unknown>>;

  /* AI */
  aiStatus(): Promise<AiStatus>;
  aiStartTask(args: { request: AiTaskRequest }): Promise<AiTaskHandle>;
  aiCancelTask(args: { taskId: string }): Promise<void>;
  aiValidateHomebrew(args: { json: Record<string, unknown> }): Promise<ValidationReport>;
  aiAddHomebrewToPack(args: { json: Record<string, unknown>; packId?: string }): Promise<ContentPack>;
  /** Desktop LAN host (see `AiHostStatus`). */
  /** Throws `consent_required` when only Codex is installed; retry with `allowUntrustedWithCodex: true` after the user agrees. */
  aiHostEnable(args?: { allowUntrustedWithCodex?: boolean }): Promise<AiHostStatus>;
  aiHostDisable(): Promise<AiHostStatus>;
  aiHostStatus(): Promise<AiHostStatus>;
  aiHostBeginPairing(): Promise<AiHostStatus>;
  aiHostRevoke(args: { deviceId: string }): Promise<AiHostStatus>;

  /* Device transfer ("Send to device" / "Receive from device"); updates stream on `link:status`.
   * The device that shows the QR / code listens (only while the dialog is open, 5 minutes, one attempt). */
  /** Open a window to send `selection`: returns the QR payload, the typed code and the address to show. */
  linkStartSend(args: { selection: LinkSelection }): Promise<LinkStatus>;
  /** Open a window to receive. */
  linkStartReceive(): Promise<LinkStatus>;
  /** Connect to another device's window: `target` is a scanned `borealis-link:v1?...` payload or a typed code; `host` (`ip:port`) goes with a code where discovery is unavailable. With `selection` this device sends. */
  linkConnect(args: { target: string; host?: string; selection?: LinkSelection }): Promise<LinkStatus>;
  linkStatus(args: { sessionId: string }): Promise<LinkStatus>;
  /** Receiver: accept the previewed items. */
  linkAccept(args: { sessionId: string }): Promise<LinkStatus>;
  linkDecline(args: { sessionId: string }): Promise<LinkStatus>;
  /** Close the window or stop the transfer; nothing partial is kept. */
  linkCancel(args: { sessionId: string }): Promise<LinkStatus>;
  /** Settings > Devices: paired devices, most recently synced first (expired pairings are dropped). */
  linkDevices(): Promise<LinkDevice[]>;
  /** Remove a device: its key is refused from now on. Returns the remaining list. */
  linkForgetDevice(args: { deviceId: string }): Promise<LinkDevice[]>;

  /* Bundles as files (Stage 0, no network): the same `borealis-bundle/1` a device transfer sends. */
  /** Desktop: build a bundle of `selection` and save it where the native save dialog says; `path` is null when cancelled.
   * `layouts` adds every user sheet layout (#87; only with sheet layouts on). A file has no handshake and Borealis 1.5.2 and
   * older refuse a whole bundle with a layout in it, so files carry layouts only when the user asks. */
  bundleExport(args: { selection: LinkSelection; layouts?: boolean }): Promise<BundleExport>;
  /** Phones: build a bundle and open the system share sheet (Android from the backend; elsewhere `dataBase64` is for the web view's share sheet). */
  bundleShare(args: { selection: LinkSelection; layouts?: boolean }): Promise<BundleShare>;
  /** Preview a `.borealis` file (a `bundle-file` token from `pickPath`, a drop or `takeOpenedBundles`). Throws a plain message for a damaged, oversize or foreign file; nothing is written. */
  bundleOpen(args: { token: string }): Promise<BundlePreview>;
  /** Apply a previewed bundle through the same validated path as a device transfer (newest edit wins; replaced copies go to the sync trash for 30 days). */
  bundleAccept(args: { bundleId: string }): Promise<LinkSummary>;
  /** Close a previewed bundle without applying it. */
  bundleDiscard(args: { bundleId: string }): Promise<void>;
  /** `.borealis` files the OS opened with the app, as `bundle-file` tokens. Call after `takeOpenedFiles`. */
  takeOpenedBundles(): Promise<PickedPath[]>;

  /* First-run AI setup (desktop). Install output streams on `aisetup:event`. */
  aiSetupStatus(): Promise<AiSetupStatus>;
  /** Step 1 of an install: the UI calls this only after the user accepts the consent dialog. */
  aiSetupConfirmInstall(args: { provider: AiSetupProviderId }): Promise<AiInstallConsent>;
  /** Step 2: runs the official install; refused without a valid one-time `consentToken`. */
  aiSetupInstall(args: { provider: AiSetupProviderId; consentToken: string }): Promise<void>;
  /** Shows the sign-in command; `openTerminal` opens a terminal with it where supported. Borealis never handles credentials. */
  aiSetupLogin(args: { provider: AiSetupProviderId; openTerminal?: boolean }): Promise<AiLoginHelp>;
  /** Remember that the first-run screen was finished (or skipped). */
  aiSetupComplete(args: { skipped?: boolean }): Promise<void>;

  /* Import anything; progress streams over `import:event` */
  importStart(args: ImportStartRequest): Promise<{ draftId: string }>;
  importGetDraft(args: { draftId: string }): Promise<ImportDraft>;
  importChooseParent(args: { draftId: string; classId: string; allowUntrustedWithCodex?: boolean }): Promise<ImportDraft>;
  /** Streams; `elementId` limits the instruction to one element (the per-element "fix with AI"). Resolves once the revision is accepted. */
  importRevise(args: { draftId: string; instruction: string; elementId?: string; allowUntrustedWithCodex?: boolean }): Promise<void>;
  /** Manual JSON edit; the element is re-validated and returned inside the draft. */
  importUpdateElement(args: { draftId: string; elementId: string; json: Record<string, unknown> }): Promise<ImportDraft>;
  /** Mark an element that needs checking as fine (or undo that). */
  importAcceptElement(args: { draftId: string; elementId: string; accepted: boolean }): Promise<ImportDraft>;
  /** Force an element to text only (true), to full rules (false), or back to automatic (null). */
  importSetTextOnly(args: { draftId: string; elementId: string; textOnly: boolean | null }): Promise<ImportDraft>;
  /** Streams like importRevise (ends with stage "ready" or "error"; then call importGetDraft): generate the element again from the given source lines (the generation path, not a revision). */
  importRelocateElement(args: { draftId: string; elementId: string; startLine: number; endLine: number; allowUntrustedWithCodex?: boolean }): Promise<void>;
  /** Streams like importRelocateElement: generate the element again from its current passage. The draft is unchanged when the model call fails. */
  importRegenerateElement(args: { draftId: string; elementId: string; allowUntrustedWithCodex?: boolean }): Promise<void>;
  importFinalize(args: { draftId: string } & ImportFinalizeRequest): Promise<ContentPack>;
  importDiscard(args: { draftId: string }): Promise<void>;
  /** Builds the opt-in bug report and keeps it for sending; sends nothing. */
  importReportPreview(args: ImportReportRequest): Promise<ImportReportPreview>;
  /** Sends exactly the previewed payload (HTTPS POST to the Borealis website). */
  importReportSend(args: { previewId: string }): Promise<ImportReportSent>;

  /* Homebrew creator (1.5.0; specs/homebrew-creator-spec.md section 15.2). Hidden until `AppSettings.creatorEnabled` (HC3). */
  /** Every creator form: fields, sub-tabs, bindings and defaults per edition. */
  homebrewKinds(): Promise<HomebrewKindDescriptor[]>;
  /** Every rule block the forms offer (grant, select, list, stat and each custom rule kind). */
  homebrewBlockCatalog(): Promise<HomebrewBlockSpec[]>;
  /** The statistic picker's groups. */
  homebrewStatCatalog(): Promise<HomebrewStatGroup[]>;
  /** NEW PACK: writes the pack (with its Source element) and hot-reloads content. */
  homebrewCreatePack(args: { request: HomebrewPackRequest }): Promise<ContentPack>;
  homebrewUpdatePack(args: { packId: string; patch: HomebrewPackPatch }): Promise<ContentPack>;
  homebrewListElements(args: { packId: string }): Promise<HomebrewElementSummary[]>;
  /** A new element of `kind` (from a copy of `copyFrom`, as a child of `parentId`; `deepCopy` copies a class's features and subclasses too).
   * With `parentKey`, the child is made inside that child form of the parent's draft (a variant's own feature, a trait's lineage option). */
  homebrewNewDraft(args: { packId: string; kind: HomebrewKindId; copyFrom?: string; parentId?: string; parentKey?: string; deepCopy?: boolean }): Promise<HomebrewDraftView>;
  /** Open a saved element; resumes its draft when one exists. With `draftId` (and no `elementId`), resumes that draft:
   * a new element that was never saved has no element to open it by (`homebrewListDrafts` lists it, `elementId: null`). */
  homebrewOpenDraft(args: { packId: string; elementId?: string; draftId?: string }): Promise<HomebrewDraftView>;
  /** HC20: an override of the loaded element `elementId` (bundled SRD or imported), opened with every id kept; saved to
   * the pack's overrides it replaces the original everywhere. Refused (`invalid_argument`, a plain sentence) for a book
   * element, an element of one of the user's own packs, or one another pack already changes. */
  homebrewNewOverride(args: { packId: string; elementId: string }): Promise<HomebrewDraftView>;
  /** HC20: Revert the pack's override of `elementId` (and the child overrides saved with it): the original returns.
   * Undoable like a delete (`undoId`). */
  homebrewRevertOverride(args: { packId: string; elementId: string }): Promise<HomebrewDeleteResult>;
  /** Every edit (UI debounce 300 ms): autosaves the draft and returns the live preview, problems and generated data. */
  homebrewUpdateDraft(args: { draftId: string; form: HomebrewForm }): Promise<HomebrewDraftView>;
  /** The heavier engine checks and the 1-20 level sweep (spec 8.1 step 6). */
  homebrewCheckDraft(args: { draftId: string }): Promise<HomebrewProblem[]>;
  /** Validate, write the pack, hot-reload, delete the draft. Rejects with `invalid_argument` (details: the problems) when errors exist. */
  homebrewSaveDraft(args: { draftId: string }): Promise<HomebrewSaveResult>;
  homebrewDiscardDraft(args: { draftId: string }): Promise<void>;
  homebrewListDrafts(): Promise<HomebrewDraftSummary[]>;
  /** The local characters that use a saved child of a draft (or the saved children inside it): asked before it is removed
   * from its parent, since the save deletes it. A child the draft made is used by no one. */
  homebrewChildUse(args: { draftId: string; childKey: string }): Promise<HomebrewCharacterRef[]>;
  /** Without `confirm`: lists the local characters that use the elements and deletes only when none does. */
  homebrewDeleteElements(args: { packId: string; elementIds: string[]; confirm: boolean }): Promise<HomebrewDeleteResult>;
  /** A copy inside the same pack with a new id (deep for classes). */
  homebrewDuplicateElement(args: { packId: string; elementId: string }): Promise<HomebrewDraftView>;
  /** Multi-select edits (spec 12.5): edition and tags, a move to another homebrew pack, or duplicates; one write, one undoable step. */
  homebrewBulkEdit(args: { packId: string; elementIds: string[]; patch: HomebrewBulkPatch }): Promise<HomebrewBulkResult>;
  /** Undo a delete or a multi-select edit (the toast's Undo): the packs it wrote go back as they were, unless they changed since. */
  homebrewUndo(args: { undoId: string }): Promise<ContentPack>;
  /** Picker rows for a reference field (loaded content plus the current pack's unsaved drafts). */
  homebrewReferenceOptions(args: { target: HomebrewPickerTarget; query: string; filters: HomebrewPickerFilters; page: HomebrewPageRequest; draftId?: string }): Promise<Page<HomebrewPickerRow>>;
  /** Where used (spec 12.3): loaded elements that grant, offer (select), require or list the element. */
  homebrewWhereUsed(args: { elementId: string }): Promise<HomebrewElementRef[]>;
  /** A list by tag, or with `expandedOf` a subclass's expanded list (spec 12.4). */
  homebrewSpellList(args: { packId: string; listTag: string; expandedOf?: string | null }): Promise<HomebrewSpellListView>;
  /** Add or remove spells (own spells change their tags; loaded spells get an append in the pack). */
  homebrewSetSpellList(args: { packId: string; listTag: string; expandedOf?: string | null; add: string[]; remove: string[] }): Promise<HomebrewSpellListView>;
  /** Keep a pack's unsaved SPELL LISTS checks on the device, like a draft (none: forget them), P3 INW5c. */
  homebrewKeepSpellListChecks(args: { packId: string; kept: HomebrewKeptChecks }): Promise<void>;
  /** The unsaved SPELL LISTS checks kept for a pack, if any. */
  homebrewKeptSpellListChecks(args: { packId: string }): Promise<HomebrewKeptChecks | null>;
  /** Try it: a throwaway character with the draft, never saved or listed. */
  homebrewTrialStart(args: { draftId: string; setup: HomebrewTrialSetup }): Promise<HomebrewTrialView>;
  homebrewTrialUpdate(args: { trialId: string; change: HomebrewTrialChange }): Promise<HomebrewTrialView>;
  homebrewTrialEnd(args: { trialId: string }): Promise<void>;
  /**
   * The options of one of the trial character's choices (spec 9 "Choices"): the same rows `getSlotOptions` answers for a
   * character, so Try it lists them with the Build pickers. `slotId` is a `SelectionSlot.id` of the trial's snapshot.
   */
  homebrewTrialOptions(args: { trialId: string; slotId: string; query?: string; limit?: number; offset?: number }): Promise<Page<SlotOption>>;
  /** `.borealis-pack.zip` (spec 14.2): desktop save dialog (`path`), Android the share sheet (`shared`), elsewhere the bytes
   * (`dataBase64`) for the web view's share sheet. `leaveOutCopiedText` (HC8) leaves descriptions copied from non-SRD packs out. */
  homebrewExportPack(args: { packId: string; leaveOutCopiedText: boolean }): Promise<HomebrewExportResult>;
}

export type CommandName = keyof ApiMethods;

/** Method name -> Tauri command name. Completeness enforced by the type. */
export const COMMANDS = {
  appVersion: "app_version",
  listCharacters: "list_characters",
  createCharacter: "create_character",
  loadCharacter: "load_character",
  getSnapshot: "get_snapshot",
  saveCharacter: "save_character",
  saveCharacterAs: "save_character_as",
  closeCharacter: "close_character",
  deleteCharacter: "delete_character",
  duplicateCharacter: "duplicate_character",
  updateCharacterMeta: "update_character_meta",
  setPortrait: "set_portrait",
  importCharacter: "import_character",
  recheckMissingContent: "recheck_missing_content",
  exportCharacter: "export_character",
  getSlotOptions: "get_slot_options",
  applySelection: "apply_selection",
  clearSelection: "clear_selection",
  switchVersion: "switch_version",
  replaceSpell: "replace_spell",
  setXp: "set_xp",
  levelUp: "level_up",
  levelDown: "level_down",
  addMulticlass: "add_multiclass",
  splitMulticlass: "split_multiclass",
  setClassLevels: "set_class_levels",
  setHpRoll: "set_hp_roll",
  setAbilityMethod: "set_ability_method",
  setBaseScore: "set_base_score",
  rollAbilities: "roll_abilities",
  assignStandardArray: "assign_standard_array",
  resetAbilities: "reset_abilities",
  setCharacterOptions: "set_character_options",
  previewSourceRestrictions: "preview_source_restrictions",
  setSourceRestrictions: "set_source_restrictions",
  setAllowCrossEdition: "set_allow_cross_edition",
  getCompatibilityReport: "get_compatibility_report",
  getRulesetProfile: "get_ruleset_profile",
  listCharacterOptions: "list_character_options",
  classCountsByEdition: "class_counts_by_edition",
  startOverInEdition: "start_over_in_edition",
  setSpellPrepared: "set_spell_prepared",
  previewConvertTo2024: "preview_convert_to_2024",
  applyConvertTo2024: "apply_convert_to_2024",
  spendResource: "spend_resource",
  restoreResource: "restore_resource",
  shortRest: "short_rest",
  longRest: "long_rest",
  setToggle: "set_toggle",
  setCondition: "set_condition",
  setExhaustion: "set_exhaustion",
  setHeroicInspiration: "set_heroic_inspiration",
  spendSpellSlot: "spend_spell_slot",
  restoreSpellSlot: "restore_spell_slot",
  setConcentration: "set_concentration",
  addTracker: "add_tracker",
  updateTracker: "update_tracker",
  removeTracker: "remove_tracker",
  spendTracker: "spend_tracker",
  restoreTracker: "restore_tracker",
  takeDamage: "take_damage",
  regainHitPoints: "regain_hit_points",
  setTempHitPoints: "set_temp_hit_points",
  spendHitDie: "spend_hit_die",
  restoreHitDie: "restore_hit_die",
  chooseWeaponMasteries: "choose_weapon_masteries",
  setWildShapeForms: "set_wild_shape_forms",
  chooseEquipmentPackage: "choose_equipment_package",
  searchItems: "search_items",
  listItemCategories: "list_item_categories",
  listBaseItems: "list_base_items",
  addItem: "add_item",
  removeItem: "remove_item",
  equipItem: "equip_item",
  unequipItem: "unequip_item",
  setItemRequirementsOverride: "set_item_requirements_override",
  listAddedPickOptions: "list_added_pick_options",
  addPick: "add_pick",
  removePick: "remove_pick",
  setAttuned: "set_attuned",
  addToAttacks: "add_to_attacks",
  setRolledMax: "set_rolled_max",
  rerollMax: "reroll_max",
  storeItem: "store_item",
  moveItem: "move_item",
  reorderItems: "reorder_items",
  updateItemDetails: "update_item_details",
  extractPack: "extract_pack",
  adjustCoins: "adjust_coins",
  setCoins: "set_coins",
  convertCoins: "convert_coins",
  setStorageNames: "set_storage_names",
  explainStat: "explain_stat",
  updateDetails: "update_details",
  upsertAttack: "upsert_attack",
  removeAttack: "remove_attack",
  moveAttack: "move_attack",
  updateCompanion: "update_companion",
  addCompanion: "add_companion",
  removeCompanion: "remove_companion",
  renderSheet: "render_sheet",
  exportSheet: "export_sheet",
  shareSheet: "share_sheet",
  layoutCatalogue: "layout_catalogue",
  listLayouts: "list_layouts",
  readLayout: "read_layout",
  saveLayout: "save_layout",
  importLayout: "import_layout",
  exportLayout: "export_layout",
  shareLayout: "share_layout",
  deleteLayout: "delete_layout",
  setDefaultLayout: "set_default_layout",
  setClassic: "set_classic",
  listDesigns: "list_designs",
  setCharacterDesign: "set_character_design",
  setCharacterArt: "set_character_art",
  designInfo: "design_info",
  composePreview: "compose_preview",
  adaptSwap: "adapt_swap",
  betterArrangement: "better_arrangement",
  nearestNeighbour: "nearest_neighbour",
  searchCompendium: "search_compendium",
  getElement: "get_element",
  compendiumFacets: "compendium_facets",
  search: "search",
  searchIndexStatus: "search_index_status",
  getSearchPassage: "get_search_passage",
  semanticStatus: "semantic_status",
  semanticDownloadStart: "semantic_download_start",
  semanticDownloadPause: "semantic_download_pause",
  semanticDownloadCancel: "semantic_download_cancel",
  semanticDeleteModel: "semantic_delete_model",
  semanticModelLicense: "semantic_model_license",
  listPacks: "list_packs",
  importPack: "import_pack",
  previewImportPack: "preview_import_pack",
  installImportPreview: "install_import_preview",
  cancelImportPreview: "cancel_import_preview",
  takeOpenedFiles: "take_opened_files",
  setPackEnabled: "set_pack_enabled",
  removePack: "remove_pack",
  listSources: "list_sources",
  setSourceEdition: "set_source_edition",
  listIndexes: "list_indexes",
  addIndex: "add_index",
  removeIndex: "remove_index",
  updateIndexes: "update_indexes",
  clearDownloadedContent: "clear_downloaded_content",
  scan5etoolsFolder: "scan_5etools_folder",
  stage5etoolsZip: "stage_5etools_zip",
  stage5etoolsFiles: "stage_5etools_files",
  stage5etoolsUrl: "stage_5etools_url",
  list5etoolsUrls: "list_5etools_urls",
  remove5etoolsUrl: "remove_5etools_url",
  update5etoolsUrl: "update_5etools_url",
  import5etools: "import_5etools",
  getSettings: "get_settings",
  saveSettings: "save_settings",
  pickPath: "pick_path",
  takePickedFiles: "take_picked_files",
  setAiOverride: "set_ai_override",
  getDataDirs: "get_data_dirs",
  setDocumentsDir: "set_documents_dir",
  setPortraitLibraryDir: "set_portrait_library_dir",
  listPortraitLibrary: "list_portrait_library",
  portraitLibraryImage: "portrait_library_image",
  setVaultDir: "set_vault_dir",
  vaultTree: "vault_tree",
  vaultRead: "vault_read",
  vaultSave: "vault_save",
  vaultCreateNote: "vault_create_note",
  setCharacterNote: "set_character_note",
  vaultCreateCharacterNote: "vault_create_character_note",
  vaultDelete: "vault_delete",
  vaultRenamePreview: "vault_rename_preview",
  vaultRename: "vault_rename",
  vaultResolve: "vault_resolve",
  vaultBacklinks: "vault_backlinks",
  vaultTags: "vault_tags",
  vaultSearch: "vault_search",
  vaultImage: "vault_image",
  vaultLinkText: "vault_link_text",
  vaultAttach: "vault_attach",
  vaultWatch: "vault_watch",
  vaultOpenUrl: "vault_open_url",
  setSecondaryContentDir: "set_secondary_content_dir",
  unlinkSecondaryContentDir: "unlink_secondary_content_dir",
  restoreDefaultSettings: "restore_default_settings",
  clearCaches: "clear_caches",
  contentUpdateStatus: "content_update_status",
  appUpdateStatus: "app_update_status",
  checkAppUpdate: "check_app_update",
  installAppUpdate: "install_app_update",
  openDownloadPage: "open_download_page",
  openLink: "open_link",
  openAppFolder: "open_app_folder",
  getRecentLogs: "get_recent_logs",
  shareLogs: "share_logs",
  restartApp: "restart_app",
  hapticsEnabled: "haptics_enabled",
  acceptanceDigest: "acceptance_digest",
  aiStatus: "ai_status",
  aiStartTask: "ai_start_task",
  aiCancelTask: "ai_cancel_task",
  aiValidateHomebrew: "ai_validate_homebrew",
  aiAddHomebrewToPack: "ai_add_homebrew_to_pack",
  aiHostEnable: "ai_host_enable",
  aiHostDisable: "ai_host_disable",
  aiHostStatus: "ai_host_status",
  aiHostBeginPairing: "ai_host_begin_pairing",
  aiHostRevoke: "ai_host_revoke",
  linkStartSend: "link_start_send",
  linkStartReceive: "link_start_receive",
  linkConnect: "link_connect",
  linkStatus: "link_status",
  linkAccept: "link_accept",
  linkDecline: "link_decline",
  linkCancel: "link_cancel",
  linkDevices: "link_devices",
  linkForgetDevice: "link_forget_device",
  bundleExport: "bundle_export",
  bundleShare: "bundle_share",
  bundleOpen: "bundle_open",
  bundleAccept: "bundle_accept",
  bundleDiscard: "bundle_discard",
  takeOpenedBundles: "take_opened_bundles",
  aiSetupStatus: "ai_setup_status",
  aiSetupConfirmInstall: "ai_setup_confirm_install",
  aiSetupInstall: "ai_setup_install",
  aiSetupLogin: "ai_setup_login",
  aiSetupComplete: "ai_setup_complete",
  importStart: "import_start",
  importGetDraft: "import_get_draft",
  importChooseParent: "import_choose_parent",
  importRevise: "import_revise",
  importUpdateElement: "import_update_element",
  importAcceptElement: "import_accept_element",
  importSetTextOnly: "import_set_text_only",
  importRelocateElement: "import_relocate_element",
  importRegenerateElement: "import_regenerate_element",
  importFinalize: "import_finalize",
  importDiscard: "import_discard",
  importReportPreview: "import_report_preview",
  importReportSend: "import_report_send",
  homebrewKinds: "homebrew_kinds",
  homebrewBlockCatalog: "homebrew_block_catalog",
  homebrewStatCatalog: "homebrew_stat_catalog",
  homebrewCreatePack: "homebrew_create_pack",
  homebrewUpdatePack: "homebrew_update_pack",
  homebrewListElements: "homebrew_list_elements",
  homebrewNewDraft: "homebrew_new_draft",
  homebrewOpenDraft: "homebrew_open_draft",
  homebrewNewOverride: "homebrew_new_override",
  homebrewRevertOverride: "homebrew_revert_override",
  homebrewUpdateDraft: "homebrew_update_draft",
  homebrewCheckDraft: "homebrew_check_draft",
  homebrewSaveDraft: "homebrew_save_draft",
  homebrewDiscardDraft: "homebrew_discard_draft",
  homebrewListDrafts: "homebrew_list_drafts",
  homebrewDeleteElements: "homebrew_delete_elements",
  homebrewChildUse: "homebrew_child_use",
  homebrewDuplicateElement: "homebrew_duplicate_element",
  homebrewBulkEdit: "homebrew_bulk_edit",
  homebrewReferenceOptions: "homebrew_reference_options",
  homebrewWhereUsed: "homebrew_where_used",
  homebrewSpellList: "homebrew_spell_list",
  homebrewSetSpellList: "homebrew_set_spell_list",
  homebrewKeepSpellListChecks: "homebrew_keep_spell_list_checks",
  homebrewKeptSpellListChecks: "homebrew_kept_spell_list_checks",
  homebrewUndo: "homebrew_undo",
  homebrewTrialStart: "homebrew_trial_start",
  homebrewTrialUpdate: "homebrew_trial_update",
  homebrewTrialEnd: "homebrew_trial_end",
  homebrewTrialOptions: "homebrew_trial_options",
  homebrewExportPack: "homebrew_export_pack",
} as const satisfies Record<CommandName, string>;

/** Backend -> UI push events (Tauri `emit`). */
export interface ApiEvents {
  "ai:event": AiEvent;
  "aisetup:event": AiSetupEvent;
  "import:event": ImportEvent;
  "content:progress": ContentProgress;
  /** The "new version available" check finished. */
  "appupdate:status": AppUpdateStatus;
  /** Install and restart is downloading the update. */
  "appinstall:progress": AppInstallProgress;
  /** 5etools import progress (`import_5etools_progress`). */
  "import5etools:progress": ContentProgress;
  /** Content store hot-reloaded: UI should refetch packs, catalogues and open slot options. */
  "content:reloaded": { reason: string };
  /** The OS handed the app a file; collect it with `takeOpenedFiles`. */
  "content:open-file": Record<string, never>;
  /** Files dropped on the window from the OS: tokens and names only; read them with `takePickedFiles`. */
  "files:dropped": FileDrop;
  /** Keyword index build / update progress. */
  "search:index-status": SearchIndexStatus;
  /** Semantic model download progress (start, pause, cancel, verify, done, failure). */
  "semantic:download": SemanticDownload;
  /** Semantic index progress (loading the model, indexing, paused, ready, disabled by the NaN guard). */
  "semantic:index": SemanticIndexing;
  /** A device transfer session changed (phase, preview, progress, result). */
  "link:status": LinkStatus;
  /** Another app changed files in the open vault (debounced batches). */
  "vault:changed": VaultChange;
  /** Phones: the app went to the background or came back to the foreground. */
  "app:lifecycle": AppLifecycle;
}
export type EventName = keyof ApiEvents;

/** Tauri event names for `ApiEvents`. */
export const EVENTS = {
  "ai:event": "borealis://ai-event",
  "aisetup:event": "borealis://ai-setup-event",
  "import:event": "borealis://import-event",
  "content:progress": "borealis://content-progress",
  "appupdate:status": "borealis://app-update",
  "appinstall:progress": "borealis://app-install",
  "import5etools:progress": "borealis://import_5etools_progress",
  "content:reloaded": "borealis://content-reloaded",
  "content:open-file": "borealis://open-file",
  "files:dropped": "borealis://file-drop",
  "search:index-status": "search://index-status",
  "semantic:download": "borealis://semantic-download",
  "semantic:index": "borealis://semantic-index",
  "link:status": "borealis://link-status",
  "vault:changed": "borealis://vault-changed",
  "app:lifecycle": "borealis://app-lifecycle",
} as const satisfies Record<EventName, string>;

export interface Api extends ApiMethods {
  subscribe<E extends EventName>(event: E, handler: (payload: ApiEvents[E]) => void): Unsubscribe;
  /** "mock" when no backend is attached (browser dev / tests). */
  readonly kind: "tauri" | "mock";
}

/** Convenience re-exports for UI code. */
export type { AiMessage, AiMode };
