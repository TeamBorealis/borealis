//! Compendium services: ranked search with filters, element detail and facets.

use crate::compendium_class::ClassLabels;
use crate::compendium_monster::monster_html;
use crate::dto::{ElementSummary, Page};
use crate::dto_ext::{CompendiumFacets, CompendiumQuery, ElementDetail, ElementFact, Facet};
use crate::elements::{plain_text, summary};
use crate::error::{ApiError, ApiResult};
use crate::gear_info::{category, cost_cp};
use crate::ids::{title_case, ui_type};
use crate::sanitize::sanitize_html;
use crate::state::{AppState, ContentHub};
use borealis_content::{ContentStore, Element, Ruleset};
use std::collections::{BTreeMap, HashSet};

const DEFAULT_PAGE: usize = 50;
const MAX_PAGE: usize = 500;
pub(crate) const MAX_QUERY_CHARS: usize = 200;
/// Plumbing types the compendium never lists.
const HIDDEN_TYPES: [&str; 4] = ["multiclass", "asi", "list", "source"];
/// Engine-derived type searchable on request (`types: ["multiclass"]`): the level-up flyout reads
/// each class's multiclass prerequisite from it.
pub(crate) const MULTICLASS_TYPE: &str = "Multiclass";
const TYPE_LABELS: [(&str, &str); 16] = [
    ("race", "Races"),
    ("subrace", "Subraces"),
    ("class", "Classes"),
    ("archetype", "Subclasses"),
    ("fighting-style", "Fighting styles"),
    ("background", "Backgrounds"),
    ("feat", "Feats"),
    ("spell", "Spells"),
    ("weapon", "Weapons"),
    ("armor", "Armor"),
    ("item", "Gear"),
    ("magic-item", "Magic items"),
    ("skill", "Skills"),
    ("language", "Languages"),
    ("class-feature", "Class features"),
    ("racial-trait", "Racial traits"),
];
/// Setters shown as plain facts, in order.
const FACT_SETTERS: [(&str, &str); 10] = [
    ("level", "Level"),
    ("school", "School"),
    ("time", "Casting time"),
    ("range", "Range"),
    ("duration", "Duration"),
    ("rarity", "Rarity"),
    ("armorClass", "Armor class"),
    ("stealth", "Stealth"),
    ("strength", "Strength required"),
    ("speed", "Speed"),
];

fn type_label(ty: &str) -> String {
    TYPE_LABELS.iter().find(|(id, _)| *id == ty).map_or_else(
        || title_case(&ty.replace('-', " ")),
        |(_, l)| (*l).to_string(),
    )
}

pub(crate) fn is_listed(el: &Element, wanted_types: Option<&[String]>) -> bool {
    let ty = ui_type(&el.ty);
    match wanted_types {
        Some(t) if !t.is_empty() => t.iter().any(|w| w == ty),
        _ => !HIDDEN_TYPES.contains(&ty),
    }
}

/// 0 exact, 1 prefix, 2 word prefix, 3 substring of the name; `None` when the name misses.
pub(crate) fn name_rank(name: &str, needle: &str) -> Option<u8> {
    let n = name.to_lowercase();
    if n == needle {
        Some(0)
    } else if n.starts_with(needle) {
        Some(1)
    } else if n
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w.starts_with(needle))
    {
        Some(2)
    } else if n.contains(needle) {
        Some(3)
    } else {
        None
    }
}

const DESCRIPTION_RANK: u8 = 4;

pub(crate) fn parse_ruleset(text: Option<&str>) -> ApiResult<Option<Ruleset>> {
    match text {
        None | Some("any" | "") => Ok(None),
        Some("dnd2014") => Ok(Some(Ruleset::Dnd2014)),
        Some("dnd2024") => Ok(Some(Ruleset::Dnd2024)),
        Some(_) => Err(ApiError::invalid("Unknown ruleset.")),
    }
}

impl AppState {
    /// Search the whole content store. Name matches rank above description matches; ties sort by
    /// element type then name. Once the Lore keyword index is ready, the description tier comes from it
    /// (stemmed, typo tolerant, ordered by relevance) instead of a substring scan of every description; the name
    /// tiers and every filter are unchanged.
    ///
    /// # Errors
    /// `invalid_argument` for an overlong query or unknown ruleset.
    pub fn search_compendium(&self, q: &CompendiumQuery) -> ApiResult<Page<ElementSummary>> {
        if q.query.chars().count() > MAX_QUERY_CHARS {
            return Err(ApiError::invalid("The search text is too long."));
        }
        let ruleset = parse_ruleset(q.ruleset.as_deref())?;
        let hub = self.hub()?;
        let needle = q.query.trim().to_lowercase();
        let wanted = |e: &Element| {
            is_listed(e, q.types.as_deref())
                && q.sources
                    .as_ref()
                    .is_none_or(|s| s.is_empty() || s.contains(&e.source))
                && ruleset.is_none_or(|r| e.ruleset.is_none_or(|x| x.compatible_with(r)))
        };
        let indexed = if needle.is_empty() {
            None
        } else {
            self.lore_element_ids(&hub, &needle, q.types.as_deref())
        };
        let mut hits: Vec<(u8, &Element)> = hub
            .store
            .iter()
            .map(|s| s.element.as_ref())
            .chain(hub.derived_elements(MULTICLASS_TYPE))
            .filter(|e| wanted(e))
            .filter_map(|e| {
                if needle.is_empty() {
                    return Some((0, e));
                }
                name_rank(&e.name, &needle)
                    .or_else(|| {
                        (indexed.is_none()
                            && plain_text(&e.description).to_lowercase().contains(&needle))
                        .then_some(DESCRIPTION_RANK)
                    })
                    .map(|r| (r, e))
            })
            .collect();
        hits.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| ui_type(&a.1.ty).cmp(ui_type(&b.1.ty)))
                .then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()))
                .then_with(|| a.1.id.cmp(&b.1.id))
        });
        if let Some(ids) = indexed {
            let named: HashSet<&str> = hits.iter().map(|(_, e)| e.id.as_str()).collect();
            let extra: Vec<(u8, &Element)> = ids
                .iter()
                .filter(|id| !named.contains(id.as_str()))
                .filter_map(|id| hub.element(id))
                .filter(|e| wanted(e))
                .map(|e| (DESCRIPTION_RANK, e))
                .collect();
            hits.extend(extra);
        }
        let total = hits.len();
        let take = if q.limit == 0 {
            DEFAULT_PAGE
        } else {
            q.limit.min(MAX_PAGE)
        };
        let classes = ClassLabels::new(&hub.store);
        let items = hits
            .into_iter()
            .skip(q.offset)
            .take(take)
            .map(|(_, e)| ElementSummary {
                subclass_of: classes.of(e),
                ..summary(&hub.store, e)
            })
            .collect();
        Ok(Page { total, items })
    }

    /// One element with sanitised description, facts and grants (and its linked elements, with the Linked Elements setting on).
    ///
    /// # Errors
    /// `not_found` for an unknown id.
    pub fn get_element(&self, element_id: &str) -> ApiResult<ElementDetail> {
        let hub = self.hub()?;
        let el = hub
            .element(element_id)
            .ok_or_else(|| ApiError::not_found("That element does not exist."))?;
        let mut detail = element_detail(&hub, el);
        // Linked Elements (opt-in): rendering up to MAX_LINKS descriptions is paid only when the setting is on.
        if self.settings()?.linked_elements {
            detail.links = crate::element_links::links(&hub.store, el);
        }
        Ok(detail)
    }

    /// Type and source filters with their counts.
    ///
    /// # Errors
    /// `internal` when the content lock is poisoned.
    pub fn compendium_facets(&self) -> ApiResult<CompendiumFacets> {
        let hub = self.hub()?;
        let mut types: BTreeMap<&str, usize> = BTreeMap::new();
        let mut sources: BTreeMap<&str, usize> = BTreeMap::new();
        for e in hub.store.iter().map(|s| s.element.as_ref()) {
            if !is_listed(e, None) {
                continue;
            }
            *types.entry(ui_type(&e.ty)).or_default() += 1;
            *sources.entry(e.source.as_str()).or_default() += 1;
        }
        Ok(CompendiumFacets {
            types: types
                .into_iter()
                .map(|(id, count)| Facet {
                    id: id.into(),
                    label: type_label(id),
                    count,
                })
                .collect(),
            sources: sources
                .into_iter()
                .map(|(id, count)| Facet {
                    id: id.into(),
                    label: id.into(),
                    count,
                })
                .collect(),
        })
    }
}

/// One element as the description pane shows it: sanitised description, facts and grants, looked up in `hub`
/// (the element itself need not be in it: the homebrew creator previews a draft this way).
#[must_use]
pub(crate) fn element_detail(hub: &ContentHub, el: &Element) -> ElementDetail {
    element_detail_with(hub, &[], el)
}

/// [`element_detail`] of an element not loaded yet (a creator draft's), its grants and `<div element>` references
/// named from `own` (the elements written with it) before the hub.
pub(crate) fn element_detail_with(
    hub: &ContentHub,
    own: &[Element],
    el: &Element,
) -> ElementDetail {
    let store = &hub.store;
    let mut html = description_html(hub, own, el);
    html.push_str(&mastery_html(store, el));
    ElementDetail {
        summary: summary(store, el),
        description_html: html,
        facts: facts(store, el),
        grants: crate::element_grants::grants_with(store, own, el),
        changed_by: crate::homebrew_overrides::changed_by(store, &el.id),
        links: Vec::new(),
    }
}

/// The element's sanitised description, its `<div element="ID"/>` references replaced by the
/// referenced elements' text as Aurora's description panel shows them (GitHub #53), looked up in
/// `own` before the hub; a monster's stat block sections follow it.
fn description_html(hub: &ContentHub, own: &[Element], el: &Element) -> String {
    injected_description_html(el, |id| {
        own.iter().find(|o| o.id == id).or_else(|| hub.element(id))
    })
}

/// [`description_html`] for an element of `store` (the description pane's linked elements):
/// references are injected from the store.
pub(crate) fn store_description_html(store: &ContentStore, el: &Element) -> String {
    injected_description_html(el, |id| store.element(id))
}

/// The sanitised description of `el` with its references injected from `lookup`, then a
/// monster's stat block sections.
fn injected_description_html<'a>(
    el: &Element,
    lookup: impl Fn(&str) -> Option<&'a Element>,
) -> String {
    let source = |id: &str| lookup(id).map(|r| (r.name.clone(), r.description.clone()));
    let mut html = sanitize_html(&borealis_engine::inject::inject_references(
        &el.description,
        &source,
    ));
    if let Some(block) = monster_html(el) {
        html.push_str(&sanitize_html(&block));
    }
    html
}

/// A7: the rule text of each of a weapon's mastery properties, under a "Mastery: <name>"
/// heading, so the card says what the Weapon Mastery pick gives. A property is the element the
/// weapon names (by id or `supports`), else the one of that name; empty for an element with no
/// mastery property.
fn mastery_html(store: &ContentStore, el: &Element) -> String {
    use borealis_engine::mastery::{mastery_links, MASTERY_PROPERTY_TYPE};
    let named = |name: &str| {
        store
            .iter()
            .map(|s| s.element.as_ref())
            .filter(|m| m.ty == MASTERY_PROPERTY_TYPE)
            .find(|m| m.name.eq_ignore_ascii_case(name))
    };
    let html: String = mastery_links(el, |id| store.element(id), named)
        .into_iter()
        .map(|l| {
            let name = l
                .element
                .map_or_else(|| title_case(l.name), |m| m.name.clone());
            let rule = l.element.map_or("", |m| m.description.as_str());
            format!("<h4>Mastery: {name}</h4>{rule}")
        })
        .collect();
    if html.is_empty() {
        return html;
    }
    sanitize_html(&html)
}

fn fact(label: &str, value: impl Into<String>) -> Option<ElementFact> {
    let value = value.into();
    (!value.trim().is_empty()).then(|| ElementFact {
        label: label.into(),
        value: value.trim().into(),
    })
}

fn flag(el: &Element, name: &str) -> bool {
    el.setter_value(name)
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
}

fn components(el: &Element) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (setter, letter) in [
        ("hasVerbalComponent", "V"),
        ("hasSomaticComponent", "S"),
        ("hasMaterialComponent", "M"),
    ] {
        if flag(el, setter) {
            parts.push(letter.into());
        }
    }
    let mut text = parts.join(", ");
    if let Some(m) = el
        .setter_value("materialComponent")
        .filter(|m| !m.trim().is_empty())
    {
        text.push_str(&format!(" ({})", m.trim()));
    }
    text
}

fn cost_text(el: &Element) -> String {
    el.setter("cost").map_or_else(String::new, |c| {
        let unit = c.attribute("currency").unwrap_or("gp");
        format!("{} {unit}", c.value.trim())
    })
}

fn damage_text(el: &Element) -> String {
    el.setter("damage").map_or_else(String::new, |d| {
        let kind = d.attribute("type").unwrap_or_default();
        format!("{} {kind}", d.value.trim())
    })
}

/// A weapon's category as its `Weapon Category` element names it (`Martial Melee`); empty for other elements.
fn weapon_category(store: &ContentStore, el: &Element) -> String {
    const PREFIX: &str = "ID_INTERNAL_WEAPON_CATEGORY_";
    if el.ty != "Weapon" {
        return String::new();
    }
    el.supports
        .iter()
        .find(|s| s.starts_with(PREFIX))
        .map(|id| {
            store.element(id).map_or_else(
                || title_case(&id[PREFIX.len()..].replace('_', " ").to_lowercase()),
                |c| c.name.clone(),
            )
        })
        .unwrap_or_default()
}

/// A weapon's properties as their `Weapon Property` elements name them (`Two-Handed`), a versatile weapon's with
/// its two-handed dice (`Versatile (1d10)`).
fn property_names(store: &ContentStore, el: &Element) -> Vec<String> {
    const PREFIX: &str = "ID_INTERNAL_WEAPON_PROPERTY_";
    let mut out: Vec<String> = el
        .supports
        .iter()
        .filter_map(|id| {
            let rest = id.strip_prefix(PREFIX)?;
            Some(store.element(id).map_or_else(
                || title_case(&rest.replace('_', " ").to_lowercase()),
                |p| p.name.clone(),
            ))
        })
        .collect();
    if let Some(v) = el
        .setter_value("versatile")
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        out.retain(|p| !p.eq_ignore_ascii_case("Versatile"));
        out.push(format!("Versatile ({v})"));
    }
    out
}

pub(crate) fn facts(store: &ContentStore, el: &Element) -> Vec<ElementFact> {
    let mut out: Vec<ElementFact> = Vec::new();
    out.extend(fact("Type", type_label(ui_type(&el.ty))));
    out.extend(fact("Source", el.source.clone()));
    out.extend(fact("Prerequisite", plain_text(&el.prerequisite)));
    for (setter, label) in FACT_SETTERS {
        if let Some(v) = el.setter_value(setter) {
            let v = if setter == "level" && v.trim() == "0" {
                "Cantrip"
            } else {
                v
            };
            out.extend(fact(label, v));
        }
    }
    if el.ty == "Spell" {
        out.extend(fact("Components", components(el)));
        if flag(el, "isConcentration") {
            out.extend(fact("Concentration", "Yes"));
        }
        if flag(el, "isRitual") {
            out.extend(fact("Ritual", "Yes"));
        }
    } else {
        out.extend(fact("Category", category(el)));
        out.extend(fact("Weapon category", weapon_category(store, el)));
        if cost_cp(el) > 0 {
            out.extend(fact("Cost", cost_text(el)));
        }
        out.extend(fact("Damage", damage_text(el)));
        out.extend(fact("Properties", property_names(store, el).join(", ")));
        out.extend(crate::gear_facts::mastery_names(store, el).and_then(|m| fact("Mastery", m)));
        if let Some(w) = el.setter("weight").map(|w| w.value.clone()) {
            out.extend(fact("Weight", w));
        }
        if crate::gear_info::requires_attunement(el) {
            out.extend(fact("Attunement", "Required"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::name_rank;

    #[test]
    fn name_rank_orders_exact_prefix_word_substring() {
        assert_eq!(name_rank("Fire", "fire"), Some(0));
        assert_eq!(name_rank("Fireball", "fire"), Some(1));
        assert_eq!(name_rank("Wall of Fire", "fire"), Some(2));
        assert_eq!(name_rank("Campfire", "fire"), Some(3));
        assert_eq!(name_rank("Shield", "fire"), None);
    }
}
