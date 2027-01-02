# Universal Companion System

This design extends Borealis's existing Companion model. It preserves support for generic pets, mounts, familiars, hirelings, and feature-granted companions while providing a reusable foundation for companion-related rules from any supported content source.

## Goals

- Keep one universal companion model rather than hardcoding behavior for individual classes or publishers.
- Preserve existing character data and generic companion workflows.
- Let classes, subclasses, feats, and other features define companion grants, progression, choices, costs, and capabilities through content data.
- Reuse Borealis's existing selection, prerequisite, resource, and progression systems wherever possible.
- Keep third-party rules implementations separate from the core application and its bundled SRD content.

## Current implementation status

The current implementation adds a backward-compatible foundation for companion trait metadata:

- Saved companion traits support an optional source identifier and structured effect payloads.
- The lenient character loader preserves unknown trait fields for forward compatibility.
- Companion validation preserves source/effect metadata and bounds the source length, effect count, and individual effect payload size.
- The API and character snapshot DTO carry source/effect metadata through to the UI.
- The Companion tab distinguishes feature-granted traits from editable custom traits.
- The Homebrew Creator provides a `companion_trait` rule for granting a named trait to all companions, feature-granted companions, or manually added companions.
- The Creator rule can optionally include a structured statistic modifier.
- Active class, subclass, and feat content rules can be projected into companion data.
- Regression tests cover persistence, rule validation, trait projection, and the initial supported effect family.

The first interpreted effect family is `stat_bonus`, with bounded integer bonuses to AC, hit points, speed, and the six ability scores. These are applied to derived companion statistics before skill and saving-throw projections are calculated. Unknown effect kinds or unsupported targets remain stored and visible but are not applied. This is an initial effect family, not full effect-system coverage.

Every chosen companion selection is projected into Manage, Play and the sheet, with independent saved edits. Skill dice controls use a consistent right-hand column. Selectable improvements, per-companion selection groups, and broader mechanical effect families remain future work.

## Core concepts

Keep these concepts distinct in content and runtime data:

- **Companion trait:** a named, source-aware characteristic or capability. It may be descriptive or carry structured mechanical effects.
- **Companion improvement:** a selectable or automatically granted application of one or more traits, with optional cost, prerequisites, level gates, stacking rules, and target scope.
- **Companion feature:** a class, subclass, feat, or other feature that grants traits, unlocks improvement choices, changes progression, or grants companion capabilities.
- **Companion progression:** rules for how a companion's statistics and available improvements change with character level or another feature-defined progression.
- **Companion notes:** freeform player text with no mechanical interpretation.

## Trait sources

The Companion tab should distinguish:

1. Creature traits supplied by the selected creature's stat block.
2. Feature-granted traits supplied by class, subclass, feat, or other content.
3. Selected improvements chosen through a feature's selection group.
4. User-created custom traits.
5. Freeform notes, stored separately.

Every non-custom trait should retain its source reference so the UI can explain why it is present. Derived traits should not be copied into the character's editable custom-trait list.

## Mechanical effects

Traits may contain typed effects rather than relying on prose parsing. The effect model should be extensible and validated centrally. Effect families can be added incrementally, including:

- Ability scores and ability checks.
- Armor Class, hit points, Hit Dice, and temporary hit points.
- Movement modes and speed.
- Skills and saving throws.
- Attacks, damage, actions, reactions, and multiattack.
- Resistances, immunities, vulnerabilities, and conditions.
- Senses, proficiencies, languages, and carrying capacity.

Effects need explicit stacking and override semantics and a clear source. Unsupported effects must remain visible as rules text rather than silently disappearing.

## Homebrew Creator

Content authors need a companion-feature authoring workflow that can:

- Grant or modify a companion.
- Define traits and improvements.
- Grant improvements automatically or offer a selection group.
- Set prerequisites, level gates, costs, and whether an improvement can be selected repeatedly.
- Define a shared improvement budget, reusing the selection-budget system.
- Target one chosen companion, all companions, or companions matching a declared category or type.
- Define progression breakpoints and retroactive application to newly acquired companions.

The Creator should expose structured fields and validation; authors should not need to hand-edit JSON or write code.

## Runtime and UI

The existing Companion tab remains the single general-purpose companion manager. It should display relevant sections only:

- Overview and creature statistics.
- Creature, granted, selected, and custom traits.
- Improvements and progression.
- Equipment and bonded items when applicable.
- Summoning or deployment controls when applicable.
- Combat actions and commands when applicable.
- Freeform notes.

The Play tab and character sheet should consume the same derived companion snapshot. Do not maintain duplicate UI-side counters or independently recalculate effects.

## Compatibility and invariants

- Existing saved characters with custom traits, notes, portraits, and AC, hit point, or speed bonuses must continue to load unchanged.
- Generic manually added companions must remain supported.
- Existing creature stat-block traits must remain distinguishable from user edits.
- Class progression and companion caps must be feature-defined, not hardcoded globally.
- Multiple feature-granted companions must use stable selection-slot identities and independent persistent play state and edits. Clearing a selection must not transfer its edits to another companion.
- Removing or replacing a granting feature must recalculate derived grants without deleting unrelated user-authored notes or traits.
- Core bundled content and project documentation must remain within the project's SRD-content policy.
- Rules from third-party publishers must be implemented only in separately distributed, user-importable content packs when permitted; the core model and documentation must describe those integrations in generic terms and must not reproduce or enumerate proprietary rules text, feature names, or class-specific mechanics.

## General third-party implementation approach

The universal model should be capable of representing companion systems from different publishers without naming or encoding any one proprietary implementation in the core project.

A separate content pack may use the shared model to define, as permitted by its license and the user's own content rights:

- How a companion is acquired and what forms it may take.
- Feature-defined companion progression and level-based improvements.
- Selection groups, prerequisites, replacement rules, and shared or individual budgets.
- Resource costs, activation requirements, and recovery rules.
- Companion traits, statistics, actions, and supported structured effects.
- Special interactions between a companion and its owning character.

The core application should provide generic data structures and reusable runtime behavior. It should not bundle third-party rule content, copy proprietary feature text, or include publisher-specific class names and feature lists in its documentation. Any third-party pack remains independently installed and managed by the user.

## Implementation sequence

1. Define backward-compatible content and character data models.
2. Add typed trait effects and derived companion snapshots.
3. Add Homebrew Creator authoring for companion features, traits, improvements, and progression.
4. Connect improvement choices to shared selection budgets and existing prerequisite handling.
5. Integrate derived data into the Companion tab, Play tab, and character sheet.
6. Keep publisher-specific implementations in separate, user-importable content packs rather than in core content or documentation.
7. Add migration, persistence, progression, and rules-conformance tests using SRD-compatible examples and synthetic test data.
