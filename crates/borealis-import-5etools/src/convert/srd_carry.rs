//! What an imported class or subclass takes from the bundled SRD class it is: the rules of its
//! features ([`crate::srd_features::portable`]), the play mechanics of the features that cannot
//! be taken whole ([`crate::srd_mechanics`], GitHub #133), their uses, and free casts.

use super::build::custom;
use super::{Ent, Shared};
use crate::model::Feature;
use crate::srd_mechanics::{free_casts, mechanics, FreeCast};
use crate::text::RefKind;
use borealis_content::{GrantRule, Rule, Ruleset, Sheet};
use serde_json::Value;

/// The SRD feature an imported feature is, and what of it is taken.
pub struct Carried {
    /// Element id in the SRD pack.
    pub id: String,
    /// The rules taken.
    pub rules: Vec<Rule>,
    /// `rules` are the whole feature: they replace what the prose states. Otherwise they are its
    /// play mechanics and join what the prose states.
    pub whole: bool,
    /// The SRD's sheet entry, for the usage and action it states (first printing only).
    pub sheet: Option<Sheet>,
}

fn field(e: &Ent, k: &str) -> Option<String> {
    e.raw.get(k).and_then(Value::as_str).map(str::to_string)
}

/// The rules of the bundled SRD feature this 5etools feature is (same ruleset, class, subclass
/// and name, printed in its class's own book), with the SRD element id: all of them when all are
/// portable, else the play mechanics, the latter only for an entry the data marks as SRD (a
/// homebrew class may share the name and not the numbers). A feature 5etools prints at several
/// levels takes the SRD rules of its own level range.
pub fn srd_rules(
    sh: &Shared,
    f: &Feature,
    ruleset: Ruleset,
    sub: bool,
    is_srd: bool,
) -> Option<Carried> {
    if f.source != f.class_source
        || (sub && f.subclass_source.as_deref() != Some(f.class_source.as_str()))
    {
        return None;
    }
    let index = sh.srd.features();
    let srd = if sub {
        index.subclass_feature(
            ruleset,
            &f.class_name,
            f.subclass_short_name.as_deref()?,
            &f.name,
            f.level,
        )?
    } else {
        index.class_feature(ruleset, &f.class_name, &f.name, f.level)?
    };
    let whole = index.portable_feature(ruleset, &f.name, &srd.rules);
    if !whole && !is_srd {
        return None;
    }
    let pool = if sub {
        &sh.subclass_features
    } else {
        &sh.class_features
    };
    let of_owner = |e: &&Ent| {
        field(e, "className").as_deref() == Some(f.class_name.as_str())
            && field(e, "classSource").as_deref() == Some(f.class_source.as_str())
            && field(e, "source").as_deref() == Some(f.source.as_str())
            && field(e, "subclassShortName") == f.subclass_short_name
            && field(e, "subclassSource") == f.subclass_source
    };
    let levels: Vec<u32> = pool
        .iter()
        .filter(of_owner)
        .filter(|e| field(e, "name").as_deref() == Some(f.name.as_str()))
        .filter_map(|e| e.raw.get("level").and_then(Value::as_u64))
        .filter_map(|l| u32::try_from(l).ok())
        .collect();
    // a stat the class table already counts (`monk:unarmored movement`) is not counted twice
    let table = sh.class_table_stats.get(&format!(
        "{}|{}",
        f.class_name.to_lowercase(),
        f.class_source.to_uppercase()
    ));
    let own_range: Vec<Rule> = srd
        .rules_for(f.level, &levels)
        .into_iter()
        .filter(|r| !matches!(r, Rule::Stat(s) if table.is_some_and(|t| t.contains(&s.name))))
        .collect();
    let rules = if whole {
        own_range
    } else {
        let has_own = |option: &str| {
            index.name_of(option).is_some_and(|name| {
                pool.iter()
                    .filter(of_owner)
                    .any(|e| e.name.eq_ignore_ascii_case(name))
            })
        };
        mechanics(&own_range, &has_own)
    };
    let first = levels.iter().min().is_none_or(|m| f.level <= *m);
    let sheet = srd.sheet.clone().filter(|s| {
        is_srd
            && first
            && (s.usage.is_some()
                || s.action.is_some()
                || s.descriptions
                    .iter()
                    .any(|d| d.usage.is_some() || d.action.is_some()))
    });
    (!rules.is_empty() || sheet.is_some()).then(|| Carried {
        id: srd.id.clone(),
        whole: whole && !rules.is_empty(),
        rules,
        sheet,
    })
}

/// The class or subclass whose spells [`with_free_casts`] reads.
pub struct SpellOwner<'a> {
    /// Class name.
    pub class: &'a str,
    /// Subclass short name; empty for the class itself.
    pub subclass: &'a str,
    /// Source abbreviation.
    pub source: &'a str,
    /// Ruleset.
    pub ruleset: Ruleset,
}

/// One free cast of the owner's SRD features: the imported spell and the class level it starts.
struct OwnedCast {
    spell: String,
    level: u32,
    cast: FreeCast,
}

/// The spells an SRD class or subclass always has prepared, with the free casts its SRD features
/// give (5etools states "cast it once without expending a spell slot" in prose only: Paladin's
/// Smite, Favored Enemy). A free cast that comes later than the spell (Dragon Companion at 18,
/// the spell at 9) is a second grant at its own level, as the bundled class has it. The other
/// rules stay as they are.
#[must_use]
pub fn with_free_casts(sh: &Shared, owner: &SpellOwner<'_>, rules: Vec<Rule>) -> Vec<Rule> {
    let index = sh.srd.features();
    let casts: Vec<OwnedCast> = index
        .features_of(owner.ruleset, owner.class, owner.subclass)
        .flat_map(|f| free_casts(&f.rules).into_iter().map(|c| (f.level, c)))
        .filter_map(|(level, cast)| {
            let name = index.name_of(&cast.spell)?.replace('\u{2019}', "'");
            Some(OwnedCast {
                spell: sh.link(RefKind::Spell, &name, owner.source)?,
                level,
                cast,
            })
        })
        .collect();
    rules
        .into_iter()
        .flat_map(|r| match &r {
            Rule::Grant(g) => match casts.iter().find(|c| c.spell == g.id) {
                Some(c) if c.level > g.level.unwrap_or(1) => vec![granted(g, c), r],
                Some(c) => vec![granted(g, c)],
                None => vec![r],
            },
            _ => vec![r],
        })
        .collect()
}

/// The grant `g` with the free cast `owned`, from the later of their levels.
fn granted(g: &GrantRule, owned: &OwnedCast) -> Rule {
    let mut fields = owned.cast.fields.clone();
    fields.insert("spell".into(), Value::String(g.id.clone()));
    let level = owned.level.max(g.level.unwrap_or(1));
    if level > 1 {
        fields.insert("level".into(), Value::from(level));
    }
    if let Some(list) = &g.spellcasting {
        fields.insert("spell_list".into(), Value::String(list.clone()));
    }
    custom("grant_spell", Value::Object(fields))
}
