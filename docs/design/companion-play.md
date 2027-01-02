# Companion Play and management

Manage > Companion remains the authoring and setup surface. Its overview, creature stat block,
custom traits, adjustments, resource editors and notes use the same companion snapshot as Play.

Play > Companions is present only when a character has companions. Select one companion to
see health, temporary HP, individual conditions, resource balances, checks, saves, skills,
initiative, actions, bonus actions, reactions, traits, defenses, movement and senses.
The existing roll provider records companion names in history. Imported action prose offers
attack and damage buttons only when an explicit recognized modifier or dice expression appears.
Unrecognized prose remains readable; no attack values are invented.

Session state is saved under each companion's edits, with backward-compatible defaults.
Damage taken is stored separately from derived maximum HP. Temporary HP absorbs damage first.
Companion rest buttons recover only that companion: a short rest replenishes short-rest pools;
a long rest clears damage and temporary HP and replenishes short- and long-rest pools.
Manual pools and conditions are not silently reset. These rests are independent of the owner's
rest, because not every companion or summon rests with its owner. Changing an added companion's
creature resets session damage, conditions and spent resources, preserving its authored pools.

Resource definitions are manually configured per companion in Manage: label, maximum uses and
recovery setting. They are not automatically granted by class content yet. Formula-only HP
needs a numeric creature maximum before it can be damaged or healed. Conditions are manual
tracking, not an automatic modifiers engine. The existing custom-trait mechanical effects
continue to determine companion stats.

## Trait activation and spellcasting

A custom trait can select a companion resource and an activation cost. The generic
`companion_trait` content rule also accepts `resource_cost: { resource_id, cost }`.
The resource must already exist with that ID on each affected companion.
Activating a trait spends against the current saved balance, not a copy of the owner's resource.
A missing or depleted resource disables activation. The rules text remains descriptive.

In Manage, add a spell from the installed spell compendium and enable at-will, ordinary slots,
or one or more explicit resource payments by casting level. A companion resource can represent
a slot pool of levels 1–9; slots reuse the existing casting choice and roll controls.
For daily spell uses, configure a long-rest pool (either per spell or shared); for costs in
points or charges, choose that pool. The spell and trait may spend from the same resource.
The native cast operation validates the method, checks the balance, and tracks the companion's
concentration in one update. The owner's spell slots, resources and concentration are unaffected.

The Import Creature Spells option reads structured spell blocks, adds at-will spells and
individual or shared per-day resources, and preserves already configured spells. Unlinked or
annotated spell entries remain visible in the creature stat block and need manual configuration.
No spell or creature-specific content is hardcoded into this framework.


## Multiple feature-granted companions and roll alignment

Every filled `Companion` selection is projected by its stable selection-slot key. The original
legacy `granted` companion is bound to its first chosen slot; later slots receive distinct
`granted:<slot key>` identities. The character's existing `companions` extra map stores each
extra slot's own name, portrait, notes, traits, statistics adjustments, play resources,
spellcasting and health. Clearing a slot hides that companion without transferring its edits
to another slot; selecting that slot again restores its stored edits. Manually added companions
remain separate and the builder remains responsible for selecting feature-granted creatures.

For global companion-stat rules, when several choices are present the projection isolates
each selected slot before applying the owner's calculated stats, avoiding reuse of another
creature's aggregate totals. Forced choices that cannot be isolated retain their stat-block
values. A fully scoped companion-stat engine remains future work.

Character and companion skill dice controls occupy a fixed right-hand column.

## Content-driven improvements

Use `companion_resource` to grant a named pool, and `companion_spell` to grant a reference to an installed spell with at-will, slot, or resource casting. Resources and trait bonuses may scale from character level, owning class level, proficiency, ability modifier, class name or a statistic. An optional scale adds a source multiplied by a configured factor to the base value. Grants support level and requirement gates.

`companion_improvements` defines a per-companion point allowance and explicit option references. An option can provide companion traits, pools and spells. Its `companion_improvement_cost` (or existing `selection_cost`) sets its cost in a named budget, defaulting to one. The Manage tab stores choices independently; unavailable or unaffordable options do not apply. An optional combat action on a trait provides action kind, attack modifier and damage dice. Recharge pools use a configurable d6 threshold. Shared owner rests are opt-in per companion; independent rest controls remain available.

## Remaining companion work

- More mechanical effects (equipment, conditions, movement, defenses and proficiencies).
- Generic SRD-only documentation and regression testing (no bundled third-party rules).
