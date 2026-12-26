# Universal Companion System

This design extends Borealis's existing Companion model. It must preserve generic pets, mounts, familiars, hirelings, and feature-granted companions while supporting class-specific progression such as Heliana's Tamer.

## Current implementation status

The first backward-compatible trait metadata slice is in progress on PR #132:

- Saved companion traits now support an optional source identifier and structured effect payloads.
- The lenient character loader preserves unknown trait fields for forward compatibility.
- Companion validation preserves source/effect metadata and bounds the source length, effect count, and individual effect payload size.
- The API and character snapshot DTO carry source/effect metadata through to the UI.
- The Companion tab shows source/effect metadata and separates feature-granted traits from editable custom traits.
- The Homebrew Creator now has a `companion_trait` rule for automatically granting a named trait to all, the feature-granted companion, or manually added companions.
- The Creator rule can optionally include one structured statistic modifier.
- Active class/subclass/feat content rules are projected into the Companion tab and character-sheet companion data.
- Regression tests cover persistence, rule validation, trait projection, and the first effect family.

The first interpreted effect family is `stat_bonus`, with bounded integer bonuses to AC, hit points, speed, and the six ability scores. These are applied to derived companion statistics before skill/save projections are calculated. Unknown effect kinds or unsupported targets remain stored and visible but are not applied. This is an initial effect family, not full effect-system coverage.

Selectable improvements, per-companion selection groups, and broader mechanical effect families are still future steps.

## Core concepts

Keep these concepts distinct in content and runtime data:

- **Companion trait**: a named, source-aware characteristic or ability. It may be descriptive or carry structured mechanical effects.
- **Companion improvement**: a selectable or automatically granted application of one or more traits, with optional cost, prerequisites, level gates, stacking rules, and target scope.
- **Companion feature**: a class, subclass, feat, or other feature that grants traits, unlocks improvement choices, changes progression, or grants companion capabilities.
- **Companion progression**: rules for how a companion's statistics and available improvements change with character level.
- **Companion notes**: freeform player text with no mechanical interpretation.

## Trait sources

The Companion tab should distinguish:
1. Creature traits supplied by the selected creature's stat block.
2. Feature-granted traits supplied by class/subclass/feat content.
3. Selected improvements chosen through a feature's selection group.
4. User-created custom traits.
5. Freeform notes, stored separately.

Every non-custom trait should retain its source reference so the UI can explain why it is present. Derived traits should not be copied into the character's editable custom-trait list.

## Mechanical effects

Traits may contain typed effects rather than relying on prose parsing. The effect model should be extensible and validated centrally. Initial effect families should cover:
- Ability scores and ability checks.
- AC, maximum/current HP, Hit Dice, and temporary HP.
- Movement modes and speed.
- Skills and saving throws.
- Attacks, damage, actions, reactions, and multiattack.
- Resistances, immunities, vulnerabilities, and conditions.
- Senses, proficiencies, languages, and carrying capacity.

Effects need explicit stacking/override semantics and a clear source. Unsupported effects must remain visible as rules text rather than silently disappearing.

## Homebrew Creator

Class and subclass authors need a Companion Feature authoring workflow that can:
- Grant or modify a companion.
- Define traits and improvements.
- Grant improvements automatically or offer a selection group.
- Set prerequisites, level gates, costs, and whether an improvement can be selected repeatedly.
- Define a shared improvement budget, reusing the selection-budget system.
- Target one chosen companion, all companions, or companions matching a declared category/type.
- Define progression breakpoints and retroactive application to newly acquired companions.

The Creator should expose structured fields and validation; authors should not need to hand-edit JSON or write code.

## Runtime and UI

The existing Companion tab remains the single general-purpose companion manager. It should display relevant sections only:
- Overview and creature statistics.
- Creature, granted, selected, and custom traits.
- Improvements and progression.
- Equipment and bonded items when applicable.
- Vessel/summoning controls when applicable.
- Combat actions and commands when applicable.
- Freeform notes.

The Play tab and character sheet should consume the same derived companion snapshot. Do not maintain duplicate UI-side counters or independently recalculate effects.

## Compatibility and invariants

- Existing saved characters with `customTraits`, notes, portraits, and AC/HP/speed bonuses must continue to load unchanged.
- Generic manually added companions must remain supported.
- Existing creature stat-block traits must remain distinguishable from user edits.
- Class progression and companion caps must be feature-defined, not hardcoded globally.
- Multiple companions must have stable identities and independent selections where the rules require it.
- Removing or replacing a granting feature must recalculate derived grants without deleting unrelated user-authored notes or traits.

## Heliana's Tamer acceptance target

Use the universal model to implement Pocket Familiar, Monster Trainer improvements, Soul Bond, Tame Creature and vessels, Bolster, Psychic Bond, Spell Swap, Malleable Presence, Alpha Strike, Wilful Blows, Battlefield Harvester, Adrenal Overload, Summon the Horde, and applicable bespoke familiar rules/errata. Verify each against the source book and errata; do not treat this list as proof of implementation.

## Implementation sequence

1. Define backward-compatible content and character data models.
2. Add typed trait effects and derived companion snapshots.
3. Add Homebrew Creator authoring for companion features, traits, improvements, and progression.
4. Connect improvement choices to shared selection budgets.
5. Integrate derived data into Companion tab, Play tab, and character sheet.
6. Implement Heliana's Tamer as a data-driven ruleset.
7. Add migration, persistence, progression, and rules-conformance tests.
