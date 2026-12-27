# Psionics data model

**Status:** Stage 1 design specification (draft)  
**Target branch:** `jackstable`  
**Content policy:** Bundled examples and rules text must use SRD-permitted content only.

## 1. Design principles

1. **Universal catalog, class-specific rules.** Borealis owns the catalog and its presentation. A class, feat, or feature owns acquisition, progression, costs, activation restrictions, resource management, augmentation, and replacement.
2. **No class hardcoding.** The character sheet must not check for a class name or a named third-party system.
3. **Psionics is a separate destination from Spellcasting.** Psionic abilities appear in Magic > Psionics, even when an ability references an existing spell.
4. **Reuse existing infrastructure.** Prefer existing Element, GrantRule, SelectRule, selection-budget, resource, resource-cost, and resource-regain models. Add psionic-specific fields only where the existing model cannot express the requirement.
5. **Do not force one progression model.** Order 1–9 is supported, but optional. Other content can use tiers, at-will abilities, or no rank.
6. **No duplicated spell definitions.** A psionic ability can reference a Spell element and provide only the differences.
7. **SRD-only bundled content.** The schema and engine are generic; this document does not authorize bundling non-SRD source material.

## 2. Universal access flag

Add an element-level boolean field named `gives_psionics`. It is valid on any element that can be active on a character, including Class, Class Feature, Feat, and Feat Feature.

Example:

```json
{
  "id": "ID_HOMEbrew_MENTAL_AWAKENING",
  "name": "Mental Awakening",
  "type": "Class Feature",
  "source": "Homebrew",
  "gives_psionics": true
}
```

### Visibility rule

The Magic > Psionics tab is visible when at least one currently active character element has `gives_psionics: true`.

- The check is based on active granted/selected elements, not on class identity.
- A feat or feature can unlock the tab without a psionic class.
- Multiple grants do not create multiple tabs.
- The tab disappears when no active element grants access. Character selections/data should not be destructively deleted merely because the tab is hidden.
- The flag only unlocks the destination. It does not imply a resource, power selection, progression, or activation mechanic.

## 3. Catalog entry

Use one catalog element type, **Psionic Ability**, with a structured `data.psionics` object. A single element type keeps the catalog and selection plumbing generic; the category distinguishes the kind of entry.

Proposed categories:

- `power`
- `talent`
- `discipline`
- `mode`
- `psionic_spell`
- `other`

Example:

```json
{
  "id": "ID_HOMEbrew_MIND_LANCE",
  "name": "Mind Lance",
  "type": "Psionic Ability",
  "source": "Homebrew",
  "supports": ["Psionic", "Psionic Power"],
  "description": "<p>An original homebrew ability description.</p>",
  "data": {
    "psionics": {
      "category": "power",
      "order": 3,
      "activation": {
        "time": "action",
        "range": "60 feet",
        "duration": "instantaneous"
      }
    }
  }
}
```

### Common metadata

| Field | Type | Required | Meaning |
|---|---|---:|---|
| `category` | enum | yes | One of the categories above |
| `order` | integer 1–9 | no | Universal order/rank when the source uses Orders |
| `tier` | object/string | no | System-specific tier label/rank; does not imply an Order |
| `at_will` | boolean | no | Indicates at-will use; not a resource rule |
| `activation` | object | no | Display metadata such as time, range, duration, target, and concentration |
| `spell_reference` | object | no | Optional reference to an existing Spell element |
| `contains` | array of IDs | no | Child abilities contained by a package/discipline |
| `keywords` | array of strings | no | Search/filter labels |

The ability's category and rank are descriptive catalog metadata. They do not, by themselves, grant the ability or determine whether a character can select it.

## 4. Spell references and overrides

A psionic ability that reproduces an existing spell should reference the Spell element instead of copying its entire rules text.

Proposed shape:

```json
{
  "spell_reference": {
    "id": "ID_SRD_SPELL_REFERENCE",
    "overrides": {
      "range": "A changed range, if applicable",
      "duration": "A changed duration, if applicable",
      "description": "An optional rules-text override supplied by the content author"
    }
  }
}
```

Rules:

- The reference ID must resolve to an existing Spell element.
- With no overrides, the referenced spell supplies the underlying spell details.
- Overrides are sparse: only changed fields are stored.
- The Psionic Ability remains a separate catalog entry and appears in Psionics, not Spellcasting.
- The reference does not automatically grant the spell through Spellcasting or count it as a known/prepared spell.
- If the ability is only a differently named presentation of a spell, it should still have its own psionic entry and a reference to the spell.
- If the psionic version changes mechanics materially, the override must make those differences explicit.
- A missing or invalid reference should produce a content diagnostic and a usable fallback display from the ability's own description.

The exact allowed override fields should be limited to fields the spell renderer can safely substitute. Arbitrary JSON replacement is not the intended contract.

## 5. Relationships between abilities

Use explicit relationships rather than inferring structure from names.

| Relationship | Example | Meaning |
|---|---|---|
| `contains` | Discipline → Modes | The parent groups child abilities; it does not necessarily grant every child |
| `grants` | Feature → Power | The character gains the target ability; prefer the existing GrantRule for this |
| `references_spell` | Psionic Ability → Spell | Reuses spell data without creating a second spell definition |

A Discipline is a package/grouping entry. Its Modes remain individual Psionic Ability entries so they can have their own activation metadata, prerequisites, descriptions, and selection/activation behavior.

A feature grants a power with the existing grant mechanism, targeting the `Psionic Ability` element type. A class selects powers with the existing selection mechanism, targeting the same type. The engine must distinguish a Discipline's contained Modes from abilities the character actually knows or can use.

## 6. Class-owned psionics configuration

Class-specific progression and mechanics belong to the class content, not to the universal catalog.

Proposed location:

```json
{
  "id": "ID_HOMEbrew_MIND_ARTISAN",
  "name": "Mind Artisan",
  "type": "Class",
  "source": "Homebrew",
  "gives_psionics": true,
  "data": {
    "psionics": {
      "order_progression": [
        { "class_level": 1, "maximum_order": 1 },
        { "class_level": 3, "maximum_order": 2 },
        { "class_level": 5, "maximum_order": 3 }
      ]
    }
  }
}
```

### Progression contract

- `order_progression` is optional.
- It maps class level to the maximum Order the class can access.
- The latest row at or below the character's level applies.
- Classes can use different progressions.
- If absent, the class does not impose an Order progression.
- A feat-granted psionic ability can exist without any class progression.
- Ability acquisition remains separate: maximum Order means eligible rank, not automatically known.

The Homebrew Creator should expose this as a configurable progression table. The example above is synthetic and is not copied from any published class.

### Selection and replacement

Use existing `SelectRule` slots and selection budgets where they fit. A selection slot must be able to identify that it selects Psionic Abilities and, when needed, filter by category and class progression.

The data model must preserve:

- Selection pool/slot identity.
- Number of selections and when they become available.
- Ability category restrictions.
- Maximum Order or tier restrictions.
- Prerequisites and supports filters.
- Optional selections.
- Replacement permission and timing.

Do not create a second generic selection engine. If current SelectRule fields cannot express a psionic-specific filter, add a narrowly scoped extension to the existing selection model rather than duplicating selection state and commands.

## 7. Class-specific resources, costs, activation, and augmentation

The catalog stores what an ability does and its display/activation metadata. The class owns how the character pays for and activates it.

Reuse the existing custom-rule/resource infrastructure where possible:

- `resource` defines a class-owned resource.
- `resource_cost` defines a cost paid from a named resource.
- `resource_regain` defines recovery.
- Existing character trackers remain the runtime display/storage mechanism.
- Existing `grant` and `select` rules manage acquisition.

The schema must support class-specific activation profiles and augmentation choices without assuming that every class uses Psi Points or the same tracker. A class may use points, dice, strain, a combination of resources, or no resource.

Augmentation is modeled as optional enhancements attached to an ability. Each enhancement needs a stable ID, a description/effect payload, and a cost reference resolved through the owning class's resource rules. The same ability definition must not hardcode a universal resource name such as `psi_points`.

The first implementation should not invent automatic effect execution for every free-text rule. Structured costs and supported mechanical effects can be automated; unsupported effects remain clearly presented as table-resolved text.

## 8. Suggested JSON shape summary

The intended separation is:

- Element-level `gives_psionics`: unlocks the tab.
- `type: "Psionic Ability"` + `data.psionics`: defines a catalog entry.
- Existing `grant` / `select` rules: grant and select abilities.
- Class `data.psionics.order_progression`: defines class-specific rank access.
- Existing resource rules and trackers: handle class-specific costs and recovery.
- `spell_reference`: links a psionic entry to a Spell element without duplicating it.

The exact field names and Rust types should be finalized against validation, authoring, and runtime requirements before implementing them.

## 9. Validation requirements

The schema/validator should eventually reject or diagnose:

- Unknown psionic categories.
- Orders outside 1–9.
- Invalid or duplicate ability IDs.
- Missing relationship targets.
- Cyclic containment relationships.
- A spell reference that does not resolve to a Spell element.
- Invalid override keys or values.
- Invalid progression rows, duplicate class levels, or maximum Orders outside 1–9.
- Selection rules that target the wrong element type or request an unsupported category.
- Augmentation costs that reference an undefined class resource.

Forward compatibility should preserve unknown metadata where Borealis already supports it, but unknown fields must not silently appear to work as implemented mechanics.

## 10. Non-goals for Stage 1

- No named Mystic, UA Psion, MCDM, LaserLlama, or KibblesTasty content is bundled.
- No class-specific psionic mechanics are hardcoded into the character sheet.
- No separate psionic resource tracker is introduced.
- No duplicate spell catalog is created.
- No UI or runtime behavior is implemented by this document.

## 11. Stage 1 implementation sequence

1. Finalize this data contract and decide whether each proposed field belongs in the typed Element model, typed `data` structs, or a custom rule.
2. Add schema definitions and Rust serialization/validation types.
3. Add round-trip and validation tests using original synthetic content only.
4. Add authoring form codecs for the new fields after the content contract is stable.
5. Only then proceed to the character-sheet tab and runtime integration.


## 12. Magic and Play views: selection versus use

The character sheet has two views of the same Psionics data, with deliberately different responsibilities.

### Magic > Psionics: manage and select

This is the management/configuration view. It shows the catalog entries available to the character and the selections the character is allowed to make.

- Browse eligible Psionic Abilities.
- Make, change, and replace selections when allowed by the class/feature rules.
- Review known, granted, and selected abilities, including their source and prerequisites.
- Review progression and ability details.
- It is the place where the player chooses which abilities their character has.

### Play > Psionics: use selected abilities

This is the play-time view. It shows only the abilities the character currently has access to and can use or consult during play.

- Show abilities already selected, granted, or otherwise acquired.
- Do not offer catalog browsing or new ability selection here.
- Show relevant activation information, costs, augmentation choices, and supported action controls.
- Show current resource values when relevant to using those abilities.
- It is the place where the player accesses the abilities their character already has.

### Shared data and visibility

- Both views read from the same character Psionics state; they are not separate lists or separate ownership records.
- A selection or grant made in Magic is reflected in Play.
- A valid replacement/removal in Magic updates Play accordingly.
- The Play view must not independently grant, select, or duplicate an ability.
- Both Psionics views are visible only while the character has at least one active element with `gives_psionics: true`.
- Hiding either view must not delete selections, grants, or character data.
- The Magic view is the management surface; the Play view is the use surface. This distinction should remain explicit in navigation, permissions, and tests.
