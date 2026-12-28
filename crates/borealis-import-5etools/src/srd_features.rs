//! Mechanics of the bundled SRD class and subclass features, reused for the same features of a
//! 5etools class.
//!
//! 5etools states many class features in prose only (Unarmored Defense, Fast Movement,
//! Expertise, Diamond Soul, Divine Order...). The bundled SRD packs model those exact features
//! with rules. A 5etools feature that is the SRD feature (same ruleset, class, subclass and
//! feature name, printed in its class's own book) takes the SRD feature's rules, provided every
//! one of them is a mechanic the importer can carry over unchanged ([`portable`]): ability
//! scores and their caps, AC formulas, hit points, speeds, saving throw and skill modifiers,
//! initiative, proficiency and language grants, and proficiency / language / option /
//! expertise choices. Of a feature with other rules, [`crate::srd_mechanics`] takes the play
//! mechanics. Deterministic, never AI (IM1); the SRD element id is recorded on the
//! imported feature (`data.srd_feature`).

use borealis_content::{ContentFile, Element, Rule, Ruleset, Sheet};
use serde_json::Value;
use std::collections::BTreeMap;

/// Ability scores (lower case).
const ABILITIES: [&str; 6] = [
    "strength",
    "dexterity",
    "constitution",
    "intelligence",
    "wisdom",
    "charisma",
];

/// Skill names (lower case), for `<skill>:misc`.
const SKILLS: [&str; 18] = [
    "acrobatics",
    "animal handling",
    "arcana",
    "athletics",
    "deception",
    "history",
    "insight",
    "intimidation",
    "investigation",
    "medicine",
    "nature",
    "perception",
    "performance",
    "persuasion",
    "religion",
    "sleight of hand",
    "stealth",
    "survival",
];

/// Grant types carried over.
const GRANT_TYPES: [&str; 3] = ["Proficiency", "Language", "Condition"];
/// Select types carried over (their options are core or SRD elements).
const SELECT_TYPES: [&str; 4] = ["Proficiency", "Language", "Option", "Condition"];
/// Supports of the core skill Expertise options.
const EXPERTISE_SUPPORT: &str = "ID_INTERNAL_SUPPORT_EXPERTISE";
/// Custom rule kinds carried over (engine kinds the bundled SRD 5.2.1 classes use).
const CUSTOM_KINDS: [&str; 5] = [
    "expertise",
    "skill_bonus_unproficient",
    "aura",
    "select_param",
    // SRD 5.2.1 Nature's Ward (Circle of the Land): poisoned immunity
    "condition_immunity",
];

/// One SRD feature: its id, the class level it is gained at and its rules.
#[derive(Debug, Clone, PartialEq)]
pub struct SrdFeature {
    /// Element id in the SRD pack.
    pub id: String,
    /// Class level the SRD class grants it at.
    pub level: u32,
    /// The feature's rules.
    pub rules: Vec<Rule>,
    /// The feature's sheet entry (its usage and action).
    pub sheet: Option<Sheet>,
}

impl SrdFeature {
    /// The rules that belong to a 5etools feature gained at `level` when the class prints the
    /// same-named feature at `levels` (5etools repeats "Expertise" at levels 1 and 6 where the
    /// SRD has one feature with two level-gated selects): rules gained from `level` up to the
    /// next printing; the first printing also takes the rules gained before it.
    #[must_use]
    pub fn rules_for(&self, level: u32, levels: &[u32]) -> Vec<Rule> {
        let first = levels.iter().min().is_none_or(|m| level <= *m);
        let next = levels.iter().filter(|l| **l > level).min().copied();
        self.rules
            .iter()
            .filter(|r| {
                let at = rule_level(r).unwrap_or(self.level);
                (first || at >= level) && next.is_none_or(|n| at < n)
            })
            .cloned()
            .collect()
    }
}

/// The level a rule is gated at, if any.
fn rule_level(rule: &Rule) -> Option<u32> {
    match rule {
        Rule::Stat(s) => s.level,
        Rule::Grant(g) => g.level,
        Rule::Select(s) => s.level,
        Rule::Custom(c) => c
            .fields
            .get("level")
            .and_then(Value::as_u64)
            .and_then(|l| u32::try_from(l).ok()),
        Rule::Unknown(_) => None,
    }
}

/// True for a stat the importer may carry over: a character statistic (ability score or cap,
/// AC formula part, hit points, a speed, a save or skill modifier, initiative).
fn statistic(name: &str) -> bool {
    let n = name.to_lowercase();
    let speed = |s: &str| s == "speed" || s.starts_with("speed:");
    n == "ac"
        || n.starts_with("ac:")
        || n == "hp"
        || speed(&n)
        || n.strip_prefix("innate ").is_some_and(speed)
        || n == "initiative"
        || n.starts_with("initiative:")
        || ABILITIES
            .iter()
            .any(|a| n == *a || n == format!("{a}:max") || n == format!("{a}:save:misc"))
        || SKILLS.iter().any(|s| n == format!("{s}:misc"))
}

/// True when every rule of an SRD feature is portable: statistics, helper stats that feed
/// them (or are namespaced by the feature name), proficiency / language / condition grants,
/// proficiency / language / option / condition / expertise selects and the listed engine
/// kinds. One rule outside that set keeps the whole feature out (no partial copies).
#[must_use]
pub fn portable(feature_name: &str, rules: &[Rule]) -> bool {
    let own = format!("{}:", feature_name.to_lowercase());
    let fed: Vec<String> = rules
        .iter()
        .filter_map(|r| match r {
            Rule::Stat(s) if statistic(&s.name) => Some(s.value.to_lowercase()),
            _ => None,
        })
        .collect();
    !rules.is_empty()
        && rules.iter().all(|r| match r {
            Rule::Stat(s) => {
                let n = s.name.to_lowercase();
                !n.contains(":spellcasting")
                    && (statistic(&n) || n.starts_with(&own) || fed.contains(&n))
            }
            Rule::Grant(g) => g.ty.as_deref().is_some_and(|t| GRANT_TYPES.contains(&t)),
            Rule::Select(s) => {
                SELECT_TYPES.contains(&s.ty.as_str())
                    || (s.ty == "Class Feature" && s.supports.as_deref() == Some(EXPERTISE_SUPPORT))
                    || (s.ty == "Class Feature" && srd_option_select(s.supports.as_deref()))
            }
            Rule::Custom(c) => CUSTOM_KINDS.contains(&c.kind.as_str()),
            Rule::Unknown(_) => false,
        })
}

/// Optional feature labels: the import states these choices itself (`optionalfeatureProgression`
/// selects), so the SRD's select of them would be a second one.
const OWN_CHOICE_LABELS: [&str; 6] = [
    "Fighting Style",
    "Eldritch Invocation",
    "Metamagic",
    "Pact Boon",
    "Maneuver",
    "Improvement Option",
];

/// A `Class Feature` select of the SRD's own option elements that 5etools states in prose only
/// (SRD 5.1 Favored Enemy, Humanoid Favored Enemy, Favored Terrain): the options live in the
/// bundled pack, so the imported feature can offer them. Not a choice the import makes itself
/// ([`OWN_CHOICE_LABELS`], the ability score improvement) and not a select over ids (Scholar).
pub(crate) fn srd_option_select(supports: Option<&str>) -> bool {
    let Some(first) = supports
        .and_then(|t| t.split([',', '|', '&']).next())
        .map(str::trim)
        .filter(|t| !t.is_empty())
    else {
        return false;
    };
    !first.starts_with("ID_")
        && !first.starts_with('$')
        && !OWN_CHOICE_LABELS
            .iter()
            .any(|l| first.eq_ignore_ascii_case(l) || first.eq_ignore_ascii_case(&format!("{l}s")))
}

fn normalize(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// A normalised name and the rules of the element that has it.
type NamedRules = (String, Vec<Rule>);

/// `(ruleset, class, subclass, feature)`, normalised; the subclass is empty for class features.
type Key = (Ruleset, String, String, String);

/// SRD class and subclass features by identity. A name printed at several levels (Improved Brutal
/// Strike at 13 and 17) keeps every printing; the level tells them apart.
#[derive(Debug, Default, Clone)]
pub struct SrdFeatures {
    map: BTreeMap<Key, Vec<SrdFeature>>,
    /// Statistic stats of the SRD feats, by `(ruleset, normalised name)`.
    feats: BTreeMap<(Ruleset, String), Vec<Rule>>,
    /// Names of the SRD's `Class Feature` option elements, by `(ruleset, support tag)` (the
    /// seven SRD 5.1 `Favored Terrain` options).
    options: BTreeMap<(Ruleset, String), Vec<String>>,
    /// Support tags of the SRD's `Archetype Feature` option elements, by `(ruleset, tag)`: true
    /// when every option of the tag carries stats only (SRD 5.1 Draconic Ancestor, Hunter
    /// Prey), false when one grants or chooses more (Circle of the Land Terrain's spells).
    archetype_options: BTreeMap<(Ruleset, String), bool>,
    /// The SRD's option elements (invocations, metamagic options, fighting styles: `Option` and
    /// `Class Feature` elements with a label tag), by `(ruleset, label, name)` normalised. A key
    /// printed twice is ambiguous and left out.
    option_elements: BTreeMap<(Ruleset, String, String), Option<SrdOption>>,
    /// The SRD's species traits, by `(ruleset, species, trait)` normalised.
    traits: BTreeMap<(Ruleset, String, String), SrdTrait>,
    /// The SRD's species trait options, by `(ruleset, support tag)` normalised: name, rules.
    trait_options: BTreeMap<(Ruleset, String), Vec<NamedRules>>,
    /// The SRD's feats' rules, by `(ruleset, name)` normalised.
    feat_rules: BTreeMap<(Ruleset, String), Vec<Rule>>,
    /// Names of the SRD's spells and option elements, by id.
    names: BTreeMap<String, String>,
}

/// The printing of a feature gained at `level`: the only one, else the one at that level; none
/// when that is ambiguous.
fn printing(all: &[SrdFeature], level: u32) -> Option<&SrdFeature> {
    if let [only] = all {
        return Some(only);
    }
    let mut same = all.iter().filter(|f| f.level == level);
    same.next().filter(|_| same.next().is_none())
}

/// One SRD option element (GitHub #120): its id and rules.
#[derive(Debug, Clone, PartialEq)]
pub struct SrdOption {
    /// Element id in the SRD pack.
    pub id: String,
    /// The option's rules.
    pub rules: Vec<Rule>,
}

/// One SRD species trait: its rules and sheet entry (2014 Breath Weapon: `1/Short Rest`).
#[derive(Debug, Clone, PartialEq)]
pub struct SrdTrait {
    /// The trait's rules.
    pub rules: Vec<Rule>,
    /// The trait's sheet entry.
    pub sheet: Option<Sheet>,
}

/// What a rule does, for [`missing_rules`]: rules of one group overlap (a spell granted by a
/// `grant` and by a `grant_spell`; a feat chosen by a `select` of feats and by `select_feat`).
fn rule_group(rule: &Rule) -> String {
    match rule {
        Rule::Stat(s) => format!("stat:{}", s.name.to_lowercase()),
        Rule::Grant(g) if g.ty.as_deref() == Some("Spell") => "spells".into(),
        Rule::Grant(g) => format!("grant:{}", g.ty.as_deref().unwrap_or_default()),
        Rule::Select(s) if s.ty == "Spell" => "spells".into(),
        Rule::Select(s) => format!("select:{}", s.ty),
        Rule::Custom(c) if c.kind == "select_feat" => "select:Feat".into(),
        Rule::Custom(c) if c.kind.starts_with("spell") || c.kind == "grant_spell" => {
            "spells".into()
        }
        Rule::Custom(c) => c.kind.clone(),
        Rule::Unknown(_) => "unknown".into(),
    }
}

/// The rules of `srd` of a kind `own` has none of (GitHub #120): an imported option keeps what
/// its own fields gave it (the spells of its `additionalSpells`, its proficiencies) and takes the
/// SRD option's mechanics that its prose alone states (Agonizing Blast's damage bonus, a
/// metamagic option's sorcery point cost), so nothing is granted twice.
#[must_use]
pub fn missing_rules(own: &[Rule], srd: &[Rule]) -> Vec<Rule> {
    let have: std::collections::BTreeSet<String> = own.iter().map(rule_group).collect();
    srd.iter()
        .filter(|r| !matches!(r, Rule::Unknown(_)) && !have.contains(&rule_group(r)))
        .cloned()
        .collect()
}

impl SrdFeatures {
    /// The SRD class feature `name` of `class`.
    #[must_use]
    pub fn class_feature(
        &self,
        ruleset: Ruleset,
        class: &str,
        name: &str,
        level: u32,
    ) -> Option<&SrdFeature> {
        let key = (ruleset, normalize(class), String::new(), normalize(name));
        printing(self.map.get(&key)?, level)
    }

    /// The SRD subclass feature `name` of the SRD subclass of `class` whose name contains the
    /// 5etools subclass short name (`Draconic` in `Draconic Bloodline`); none when several do.
    #[must_use]
    pub fn subclass_feature(
        &self,
        ruleset: Ruleset,
        class: &str,
        short_name: &str,
        name: &str,
        level: u32,
    ) -> Option<&SrdFeature> {
        let (class, short, name) = (normalize(class), normalize(short_name), normalize(name));
        if short.is_empty() {
            return None;
        }
        let mut hits = self.map.iter().filter(|((rs, c, sub, n), _)| {
            *rs == ruleset && *c == class && !sub.is_empty() && sub.contains(&short) && *n == name
        });
        let (_, only) = hits.next()?;
        if hits.next().is_some() {
            return None;
        }
        printing(only, level)
    }

    /// The statistic stats of the SRD feat `name` (XPHB Alert's initiative bonus): the part of
    /// a feat 5etools states in prose only; its other fields convert from the 5etools entry.
    #[must_use]
    pub fn feat_statistics(&self, ruleset: Ruleset, name: &str) -> &[Rule] {
        self.feats
            .get(&(ruleset, normalize(name)))
            .map_or(&[], Vec::as_slice)
    }

    /// The rules of the SRD feat `name`.
    #[must_use]
    pub fn feat_rules(&self, ruleset: Ruleset, name: &str) -> &[Rule] {
        self.feat_rules
            .get(&(ruleset, normalize(name)))
            .map_or(&[], Vec::as_slice)
    }

    /// The SRD trait `name` of `species`.
    #[must_use]
    pub fn species_trait(&self, ruleset: Ruleset, species: &str, name: &str) -> Option<&SrdTrait> {
        self.traits
            .get(&(ruleset, normalize(species), normalize(name)))
    }

    /// The rules of the one SRD option of the trait `trait_name` whose name holds `label`
    /// (`Cloud Giant` in `Cloud's Jaunt (Cloud Giant)`); none when several do.
    #[must_use]
    pub fn trait_option(&self, ruleset: Ruleset, trait_name: &str, label: &str) -> &[Rule] {
        let label = normalize(label);
        let all = self
            .trait_options
            .get(&(ruleset, normalize(trait_name)))
            .map_or(&[][..], Vec::as_slice);
        let mut hits = all
            .iter()
            .filter(|(n, _)| !label.is_empty() && n.contains(&label));
        match (hits.next(), hits.next()) {
            (Some((_, rules)), None) => rules,
            _ => &[],
        }
    }

    /// Names of the SRD `Class Feature` options that support `tag` (the options of an
    /// [`srd_option_select`]).
    #[must_use]
    pub fn option_names(&self, ruleset: Ruleset, tag: &str) -> &[String] {
        self.options
            .get(&(ruleset, tag.to_string()))
            .map_or(&[], Vec::as_slice)
    }

    /// The SRD option element `name` with the label tag `label` (`Eldritch Invocation`,
    /// `Metamagic`), if exactly one.
    #[must_use]
    pub fn option(&self, ruleset: Ruleset, label: &str, name: &str) -> Option<&SrdOption> {
        self.option_elements
            .get(&(ruleset, normalize(label), normalize(name)))?
            .as_ref()
    }

    /// [`portable`], or portable once the `Archetype Feature` selects of the SRD's own
    /// stat-only option elements are allowed too (SRD 5.1 Dragon Ancestor: the ten ancestries
    /// set `draconic-ancestor`; Hunter's Prey: three options without rules). Those options
    /// live in the bundled pack, so the imported feature can offer them.
    #[must_use]
    pub fn portable_feature(&self, ruleset: Ruleset, feature_name: &str, rules: &[Rule]) -> bool {
        if portable(feature_name, rules) {
            return true;
        }
        let own_options = |r: &&Rule| match r {
            Rule::Select(s)
                if s.ty == "Archetype Feature" && srd_option_select(s.supports.as_deref()) =>
            {
                s.supports.as_deref().is_some_and(|t| {
                    self.archetype_options.get(&(ruleset, t.trim().to_string())) == Some(&true)
                })
            }
            _ => false,
        };
        let rest: Vec<Rule> = rules.iter().filter(|r| !own_options(r)).cloned().collect();
        rest.len() < rules.len() && (rest.is_empty() || portable(feature_name, &rest))
    }

    /// The name of an SRD spell or option element.
    #[must_use]
    pub fn name_of(&self, id: &str) -> Option<&str> {
        self.names.get(id).map(String::as_str)
    }

    /// The SRD features of `class` (empty `short_name`), or of its one subclass whose name
    /// contains the 5etools subclass `short_name`.
    pub fn features_of(
        &self,
        ruleset: Ruleset,
        class: &str,
        short_name: &str,
    ) -> impl Iterator<Item = &SrdFeature> {
        let (class, short) = (normalize(class), normalize(short_name));
        self.map
            .iter()
            .filter(move |((rs, c, sub, _), _)| {
                *rs == ruleset
                    && *c == class
                    && sub.is_empty() == short.is_empty()
                    && sub.contains(&short)
            })
            .flat_map(|(_, f)| f)
    }

    /// Number of indexed features.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// True if nothing is indexed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    fn insert(&mut self, key: Key, feature: SrdFeature) {
        self.map.entry(key).or_default().push(feature);
    }

    /// Index the species traits, their options and the feats of one SRD content file.
    fn index_species(&mut self, file: &ContentFile, pack_ruleset: Option<Ruleset>) {
        let by_id: BTreeMap<&str, &Element> =
            file.elements.iter().map(|e| (e.id.as_str(), e)).collect();
        for e in &file.elements {
            let Some(ruleset) = e.ruleset.or(file.ruleset).or(pack_ruleset) else {
                continue;
            };
            match e.ty.as_str() {
                "Feat" => {
                    self.feat_rules
                        .insert((ruleset, normalize(&e.name)), e.rules.clone());
                }
                "Species Trait Option" => {
                    for tag in &e.supports {
                        self.trait_options
                            .entry((ruleset, normalize(tag)))
                            .or_default()
                            .push((normalize(&e.name), e.rules.clone()));
                    }
                }
                "Race" | "Species" | "Sub Race" => {
                    let granted = e.rules.iter().filter_map(|r| match r {
                        Rule::Grant(g) => by_id.get(g.id.as_str()),
                        _ => None,
                    });
                    for t in granted.filter(|t| t.ty == "Racial Trait") {
                        self.traits.insert(
                            (ruleset, normalize(&e.name), normalize(&t.name)),
                            SrdTrait {
                                rules: t.rules.clone(),
                                sheet: t.sheet.clone(),
                            },
                        );
                    }
                }
                _ => {}
            }
        }
    }

    /// Index the class and subclass features of one SRD content file. The class comes from the
    /// feature's `data.class` or the file's Class element; the subclass from `data.subclass` or
    /// the Archetype element that grants it; the level from `data.level` or the granting rule.
    pub fn index_file(&mut self, file: &ContentFile, pack_ruleset: Option<Ruleset>) {
        for e in &file.elements {
            if e.ty == "Spell" || e.ty == "Option" {
                self.names.insert(e.id.clone(), e.name.clone());
            }
        }
        self.index_species(file, pack_ruleset);
        let class = file.elements.iter().find(|e| e.ty == "Class");
        let mut granted: BTreeMap<&str, (Option<&str>, u32)> = BTreeMap::new();
        for owner in file
            .elements
            .iter()
            .filter(|e| e.ty == "Class" || e.ty == "Archetype")
        {
            let sub = (owner.ty == "Archetype").then_some(owner.name.as_str());
            for r in &owner.rules {
                if let Rule::Grant(g) = r {
                    granted
                        .entry(g.id.as_str())
                        .or_insert((sub, g.level.unwrap_or(1)));
                }
            }
        }
        for e in file.elements.iter().filter(|e| e.ty == "Feat") {
            let Some(ruleset) = e.ruleset.or(file.ruleset).or(pack_ruleset) else {
                continue;
            };
            let stats: Vec<Rule> = e
                .rules
                .iter()
                .filter(|r| matches!(r, Rule::Stat(s) if statistic(&s.name)))
                .cloned()
                .collect();
            if !stats.is_empty() {
                self.feats.insert((ruleset, normalize(&e.name)), stats);
            }
        }
        for e in file.elements.iter().filter(|e| e.ty == "Archetype Feature") {
            let Some(ruleset) = e.ruleset.or(file.ruleset).or(pack_ruleset) else {
                continue;
            };
            let stats_only = e.rules.iter().all(|r| matches!(r, Rule::Stat(_)));
            for tag in e.supports.iter().filter(|t| !t.starts_with("ID_")) {
                let slot = self
                    .archetype_options
                    .entry((ruleset, tag.clone()))
                    .or_insert(true);
                *slot = *slot && stats_only;
            }
        }
        for e in file
            .elements
            .iter()
            .filter(|e| e.ty == "Option" || e.ty == "Class Feature")
        {
            let Some(ruleset) = e.ruleset.or(file.ruleset).or(pack_ruleset) else {
                continue;
            };
            for tag in e.supports.iter().filter(|t| !t.starts_with("ID_")) {
                let option = SrdOption {
                    id: e.id.clone(),
                    rules: e.rules.clone(),
                };
                // the same element listed again (a fighting style several classes share) is one
                self.option_elements
                    .entry((ruleset, normalize(tag), normalize(&e.name)))
                    .and_modify(|o| {
                        if o.as_ref().is_some_and(|o| o.id != option.id) {
                            *o = None;
                        }
                    })
                    .or_insert(Some(option));
            }
        }
        for e in file.elements.iter().filter(|e| e.ty == "Class Feature") {
            let Some(ruleset) = e.ruleset.or(file.ruleset).or(pack_ruleset) else {
                continue;
            };
            for tag in e.supports.iter().filter(|t| !t.starts_with("ID_")) {
                self.options
                    .entry((ruleset, tag.clone()))
                    .or_default()
                    .push(e.name.clone());
            }
        }
        for e in &file.elements {
            let is_sub = match e.ty.as_str() {
                "Class Feature" => false,
                "Archetype Feature" => true,
                _ => continue,
            };
            let Some(ruleset) = e.ruleset.or(file.ruleset).or(pack_ruleset) else {
                continue;
            };
            let data = |k: &str| e.data.get(k).and_then(Value::as_str);
            let Some(class_name) = data("class").or(class.map(|c| c.name.as_str())) else {
                continue;
            };
            let grant = granted.get(e.id.as_str());
            let sub = if is_sub {
                match data("subclass").or(grant.and_then(|g| g.0)) {
                    Some(s) => normalize(s),
                    None => continue,
                }
            } else {
                String::new()
            };
            let level = data_level(e).or(grant.map(|g| g.1)).unwrap_or(1);
            self.insert(
                (ruleset, normalize(class_name), sub, normalize(&e.name)),
                SrdFeature {
                    id: e.id.clone(),
                    level,
                    rules: e.rules.clone(),
                    sheet: e.sheet.clone(),
                },
            );
        }
    }
}

fn data_level(e: &Element) -> Option<u32> {
    e.data
        .get("level")
        .and_then(Value::as_u64)
        .and_then(|l| u32::try_from(l).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).expect("rules")
    }

    fn file(json: &str) -> ContentFile {
        ContentFile::from_json_str(json).expect("content file")
    }

    #[test]
    fn statistics_choices_and_engine_kinds_are_portable() {
        assert!(portable(
            "Unarmored Defense",
            &rules(
                r#"[{"kind":"stat","name":"ac:ud:base","value":"10"},
                {"kind":"stat","name":"ac:calculation","value":"ac:ud","bonus":"calculation"}]"#
            )
        ));
        assert!(portable(
            "Aura of Protection",
            &rules(
                r#"[{"kind":"stat","name":"aura of protection:range","value":"10"},
                {"kind":"stat","name":"aura of protection:save bonus","value":"charisma:modifier"},
                {"kind":"stat","name":"wisdom:save:misc","value":"aura of protection:save bonus"}]"#
            )
        ));
        assert!(portable(
            "Unarmored Movement",
            &rules(
                r#"[{"kind":"stat","name":"monk:unarmored movement","value":"10","level":2},
                {"kind":"stat","name":"innate speed:misc","value":"monk:unarmored movement"}]"#
            )
        ));
        assert!(portable(
            "Divine Order",
            &rules(
                r#"[{"kind":"select","type":"Option","name":"Divine Order","supports":"Divine Order"}]"#
            )
        ));
        assert!(portable(
            "Expertise",
            &rules(
                r#"[{"kind":"select","type":"Class Feature","name":"E","number":2,"supports":"ID_INTERNAL_SUPPORT_EXPERTISE"},
                {"kind":"expertise","count":2,"level":6}]"#
            )
        ));
        // F16: the SRD 5.1 Ranger's Favored Enemy / Favored Terrain selects of its own options
        assert!(portable(
            "Favored Enemy",
            &rules(
                r#"[{"kind":"stat","name":"favored enemy:count","value":"1"},
                {"kind":"select","type":"Class Feature","name":"Favored Enemy","level":1,"supports":"Favored Enemy"},
                {"kind":"select","type":"Class Feature","name":"Favored Enemy, Humanoid","number":2,"supports":"Humanoid Favored Enemy","requirements":"ID_X"},
                {"kind":"select","type":"Language","name":"Language (Favored Enemy)","optional":true}]"#
            )
        ));
        // F10: XPHB Nature's Ward takes the SRD's immunity and resistance choice
        assert!(portable(
            "Nature's Ward",
            &rules(
                r#"[{"kind":"condition_immunity","conditions":["poisoned"]},
                {"kind":"select_param","name":"Resistance","options":["Cold","Fire"]}]"#
            )
        ));
        // choices the import makes itself stay out (no second Fighting Style / invocation select)
        for supports in [
            "Fighting Style,Fighter",
            "Eldritch Invocation",
            "Metamagic",
            "Pact Boon",
            "ID_EXPERTISE_SKILL_ARCANA|ID_X",
        ] {
            let json = format!(
                r#"[{{"kind":"select","type":"Class Feature","name":"S","supports":"{supports}"}}]"#
            );
            assert!(!portable("S", &rules(&json)), "{supports}");
        }
        assert!(portable(
            "Diamond Soul",
            &rules(
                r#"[{"kind":"grant","id":"ID_PROFICIENCY_SAVINGTHROW_WISDOM","type":"Proficiency"}]"#
            )
        ));
    }

    #[test]
    fn an_option_lends_only_the_rule_kinds_the_import_lacks() {
        // GitHub #120: spells and feat choices count once, whichever rule form states them
        let own = rules(
            r#"[{"kind":"grant_spell","spell":"ID_5ET_X_SPELL","mode":"at_will_no_slot"},
            {"kind":"select","type":"Feat","name":"F","supports":"Origin Feat"}]"#,
        );
        let srd = rules(
            r#"[{"kind":"grant","id":"ID_SRD_SPELL","type":"Spell"},
            {"kind":"select_feat","name":"F","category":"Origin"},
            {"kind":"cantrip_damage_bonus","spell_class":"Warlock","value":"charisma:modifier"},
            {"kind":"stat","name":"speed:swim","value":"speed"}]"#,
        );
        let lent = missing_rules(&own, &srd);
        assert_eq!(lent, srd[2..].to_vec());
        assert!(missing_rules(&srd, &srd).is_empty());
    }

    #[test]
    fn anything_else_keeps_the_whole_feature_out() {
        // spell slots are converted from the class's own fields
        assert!(!portable(
            "Spellcasting",
            &rules(
                r#"[{"kind":"stat","name":"paladin:spellcasting:slots:1","value":"2","level":2}]"#
            )
        ));
        // a resource counter next to a statistic
        assert!(!portable(
            "Rage",
            &rules(
                r#"[{"kind":"stat","name":"barbarian rage:count","value":"2"},
                {"kind":"stat","name":"strength","value":"1"}]"#
            )
        ));
        assert!(!portable(
            "Ability Score Improvement",
            &rules(
                r#"[{"kind":"select","type":"Class Feature","name":"I","supports":"Improvement Option"}]"#
            )
        ));
        assert!(!portable(
            "Circle Spells",
            &rules(
                r#"[{"kind":"select_param","name":"Land","options":["A"]},{"kind":"grant_spell","spell":"X"}]"#
            )
        ));
        assert!(!portable("Nothing", &[]));
    }

    #[test]
    fn repeated_printings_split_the_rules_by_level() {
        let f = SrdFeature {
            id: "X".into(),
            level: 1,
            rules: rules(
                r#"[{"kind":"select","type":"Class Feature","name":"E1","level":1,"supports":"ID_INTERNAL_SUPPORT_EXPERTISE"},
                    {"kind":"select","type":"Class Feature","name":"E6","level":6,"supports":"ID_INTERNAL_SUPPORT_EXPERTISE"},
                    {"kind":"stat","name":"strength","value":"1"}]"#,
            ),
            sheet: None,
        };
        let names = |rs: Vec<Rule>| -> Vec<String> {
            rs.iter()
                .map(|r| match r {
                    Rule::Select(s) => s.name.clone(),
                    Rule::Stat(s) => s.name.clone(),
                    _ => String::new(),
                })
                .collect()
        };
        assert_eq!(names(f.rules_for(1, &[1, 6])), ["E1", "strength"]);
        assert_eq!(names(f.rules_for(6, &[1, 6])), ["E6"]);
        assert_eq!(names(f.rules_for(1, &[1])).len(), 3);
    }

    #[test]
    fn features_index_by_class_subclass_and_level() {
        let mut idx = SrdFeatures::default();
        idx.index_file(
            &file(
                r#"{"format":"borealis-content/1","ruleset":"dnd2014","elements":[
                {"id":"C","name":"Barbarian","type":"Class","source":"S","rules":[
                    {"kind":"grant","id":"F","type":"Class Feature","level":5}]},
                {"id":"A","name":"Path of the Berserker","type":"Archetype","source":"S","rules":[
                    {"kind":"grant","id":"G","type":"Archetype Feature","level":3}]},
                {"id":"F","name":"Fast Movement","type":"Class Feature","source":"S","rules":[]},
                {"id":"G","name":"Frenzy","type":"Archetype Feature","source":"S","rules":[]},
                {"id":"H","name":"Orphan","type":"Archetype Feature","source":"S","rules":[]}]}"#,
            ),
            None,
        );
        let fm = idx
            .class_feature(Ruleset::Dnd2014, "barbarian", "Fast Movement", 1)
            .expect("class feature");
        assert_eq!((fm.id.as_str(), fm.level), ("F", 5));
        assert!(idx
            .class_feature(Ruleset::Dnd2024, "Barbarian", "Fast Movement", 1)
            .is_none());
        let fr = idx
            .subclass_feature(Ruleset::Dnd2014, "Barbarian", "Berserker", "Frenzy", 3)
            .expect("subclass feature");
        assert_eq!((fr.id.as_str(), fr.level), ("G", 3));
        assert!(idx
            .subclass_feature(Ruleset::Dnd2014, "Barbarian", "Zealot", "Frenzy", 3)
            .is_none());
        assert_eq!(
            idx.len(),
            2,
            "a subclass feature no subclass grants is left out"
        );
        // a second feature of that name at the same level makes it ambiguous
        idx.index_file(
            &file(
                r#"{"format":"borealis-content/1","ruleset":"dnd2014","elements":[
                {"id":"F2","name":"Fast Movement","type":"Class Feature","source":"S","data":{"class":"Barbarian","level":5}},
                {"id":"F3","name":"Fast Movement","type":"Class Feature","source":"S","data":{"class":"Barbarian","level":9}}]}"#,
            ),
            None,
        );
        assert!(idx
            .class_feature(Ruleset::Dnd2014, "Barbarian", "Fast Movement", 5)
            .is_none());
        // one at another level is told apart (Improved Brutal Strike at 13 and 17)
        let later = idx
            .class_feature(Ruleset::Dnd2014, "Barbarian", "Fast Movement", 9)
            .expect("the level 9 printing");
        assert_eq!(later.id, "F3");
    }

    #[test]
    fn bundled_srd_packs_index_the_class_features() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let idx = crate::srd::SrdIndex::load(&[root.join("srd-5.1"), root.join("srd-5.2.1")]);
        let f = idx.features();
        let ud = f
            .class_feature(Ruleset::Dnd2014, "Barbarian", "Unarmored Defense", 1)
            .expect("SRD 5.1 Unarmored Defense");
        assert!(portable("Unarmored Defense", &ud.rules));
        let dr = f
            .subclass_feature(
                Ruleset::Dnd2024,
                "Sorcerer",
                "Draconic",
                "Draconic Resilience",
                3,
            )
            .expect("SRD 5.2.1 Draconic Resilience");
        assert!(portable("Draconic Resilience", &dr.rules));
        assert_eq!(dr.level, 3);
        let alert = f.feat_statistics(Ruleset::Dnd2024, "Alert");
        assert!(
            matches!(alert, [Rule::Stat(s)] if s.name == "initiative" && s.value == "proficiency"),
            "{alert:?}"
        );
        assert!(f.feat_statistics(Ruleset::Dnd2014, "Alert").is_empty());
        let sc = f
            .class_feature(Ruleset::Dnd2014, "Paladin", "Spellcasting", 1)
            .expect("SRD 5.1 Paladin Spellcasting");
        assert!(!portable("Spellcasting", &sc.rules));
        // T2: the SRD 5.1 favored terrains (the PHB adds the Underdark)
        let terrains = f.option_names(Ruleset::Dnd2014, "Favored Terrain");
        assert_eq!(terrains.len(), 7, "{terrains:?}");
        assert!(terrains.iter().any(|t| t == "Swamp"));
        assert!(f
            .option_names(Ruleset::Dnd2024, "Favored Terrain")
            .is_empty());
        // F17 / F18: selects of the SRD's own stat-only Archetype Feature options are taken,
        // the Circle of the Land terrains (they grant spells) are not
        let feature = |sub: &str, name: &str| {
            f.subclass_feature(
                Ruleset::Dnd2014,
                if sub == "Draconic" {
                    "Sorcerer"
                } else if sub == "Land" {
                    "Druid"
                } else {
                    "Ranger"
                },
                sub,
                name,
                3,
            )
            .unwrap_or_else(|| panic!("SRD 5.1 {name}"))
        };
        for (sub, name) in [
            ("Draconic", "Dragon Ancestor"),
            ("Hunter", "Hunter's Prey"),
            ("Hunter", "Defensive Tactics"),
        ] {
            let rules = &feature(sub, name).rules;
            assert!(!portable(name, rules), "{name}");
            assert!(f.portable_feature(Ruleset::Dnd2014, name, rules), "{name}");
        }
        let circle = &feature("Land", "Circle Spells").rules;
        assert!(!f.portable_feature(Ruleset::Dnd2014, "Circle Spells", circle));
    }
}
