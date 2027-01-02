//! Content-defined companion grants and independently purchased improvements.
use super::{trait_from_rule, Engine};
use crate::state::ContentHub;
use borealis_character::companions::{
    CompanionImprovementGroup, CompanionImprovementOption, CompanionPlay, CompanionRecovery,
    CompanionResource, CompanionSpell, CompanionSpellPayment,
};
use borealis_character::CompanionTrait;
use borealis_content::{Element, Rule, rules::CustomRule};
use serde_json::Value;
use std::collections::BTreeSet;

fn string<'a>(v: &'a Value, key: &str) -> Option<&'a str> { v.get(key)?.as_str() }
fn number(v: &Value, snap: &Engine, level: u32) -> Option<i32> {
    if let Some(n) = v.as_i64() { return i32::try_from(n).ok(); }
    let s = v.as_str()?.trim();
    if let Ok(n) = s.parse() { return Some(n); }
    match s {
        "level" | "total_level" => Some(snap.level as i32),
        "class_level" | "owner_level" => Some(level as i32),
        "proficiency" => Some(snap.proficiency_bonus),
        _ => {
            if let Some(name) = s.strip_prefix("ability:") {
                return snap.abilities.iter().find(|a| a.name.eq_ignore_ascii_case(name)).map(|a| a.modifier);
            }
            if let Some(name) = s.strip_prefix("class:") {
                return snap.classes.iter().find(|c| c.class.as_ref().is_some_and(|e| e.name.eq_ignore_ascii_case(name))).map(|c| c.level as i32);
            }
            snap.stats.get(s.strip_prefix("stat:").unwrap_or(s)).map(|s| s.value)
        }
    }
}
fn scaled(v: &Value, key: &str, snap: &Engine, level: u32) -> Option<i32> {
    let base = number(v.get(key)?, snap, level)?;
    let Some(scale) = v.get("scale") else { return Some(base); };
    let n = number(scale.get("source")?, snap, level)?;
    let factor = scale.get("multiplier").and_then(Value::as_i64).unwrap_or(1);
    Some(base.saturating_add(n.saturating_mul(i32::try_from(factor).ok()?)))
}
fn requirement(snap: &Engine, level: u32, parsed: Result<Option<borealis_content::expr::RequirementsExpr>, borealis_content::expr::ExprError>) -> bool {
    use borealis_engine::{eval::{IdCounts, ReqEnv, feature_name_key, requirement_holds}, universe::Cond};
    let cond = match parsed { Ok(None) => return true, Ok(Some(e)) => Cond::Expr(e), Err(_) => return false };
    let mut ids = IdCounts::default();
    let mut names = IdCounts::default();
    let mut types = IdCounts::default();
    for e in &snap.elements {
        ids.add(&e.element.id);
        names.add(&feature_name_key(&e.element.name));
        types.add(&e.element.ty.to_lowercase());
    }
    let classes = snap.classes.iter().filter_map(|c| Some((c.class.as_ref()?.name.to_lowercase(), c.level as i32))).collect();
    let stats = snap.stats.iter().map(|(k,v)|(k.clone(),v.value)).collect();
    let abilities = ["strength","dexterity","constitution","intelligence","wisdom","charisma"].map(|n| snap.abilities.iter().find(|a| a.name == n).map_or(0, |a| a.score));
    requirement_holds(&cond, &ReqEnv { ids: &ids, exclude: None, abilities, total_level: snap.level as i32, class_levels: &classes, stats: &stats, rule_class_level: Some(level as i32), stat_used: None, types: Some(&types), names: Some(&names), spell_blocks: !snap.spellcasting.is_empty() })
}
fn active(rule: &CustomRule, snap: &Engine, level: u32, target: &str) -> bool {
    let f = &rule.fields;
    f.get("target").and_then(Value::as_str).is_some_and(|s| s == "all" || s == target)
        && f.get("level").and_then(Value::as_u64).is_none_or(|n| n <= u64::from(level))
        && f.get("requirements").and_then(Value::as_str).is_none_or(|r| requirement(snap, level, borealis_content::expr::RequirementsExpr::parse(r)))
}
fn option_cost(option: &Element, budget: &str) -> u32 {
    option.rules.iter().find_map(|r| {
        let Rule::Custom(r) = r else { return None; };
        if !matches!(r.kind.as_str(),"selection_cost"|"companion_improvement_cost") || r.fields.get("budget")?.as_str()? != budget { return None; }
        u32::try_from(r.fields.get("cost")?.as_u64()?).ok().filter(|n| *n > 0)
    }).unwrap_or(1)
}
struct Projection<'a> {
    hub: &'a ContentHub,
    snap: &'a Engine,
    target: &'a str,
    saved: &'a CompanionPlay,
    play: CompanionPlay,
    traits: Vec<CompanionTrait>,
    seen: BTreeSet<(String, usize)>,
}
impl Projection<'_> {
    fn grant(&mut self, owner: &Element, level: u32, index: usize, rule: &CustomRule) {
        if !active(rule, self.snap, level, self.target) || !self.seen.insert((owner.id.clone(), index)) { return; }
        let v = Value::Object(rule.fields.clone());
        let source = format!("{}#{}", owner.id,index);
        match rule.kind.as_str() {
            "companion_trait" => {
                if let Some((_, mut t)) = trait_from_rule(owner,index,rule) {
                    if let Some(effect) = v.get("effect") {
                        if let Some(value) = scaled(effect,"value",self.snap,level) {
                            if let Some(e) = t.effects.iter_mut().find(|e| e["kind"] == "stat_bonus") {
                                e["value"] = Value::from(value.clamp(-99,99));
                            } else if let Some(stat) = string(effect,"stat") {
                                t.effects.push(serde_json::json!({"kind":"stat_bonus","stat":stat,"value":value.clamp(-99,99)}));
                            }
                        }
                    }
                    if let Some(a) = v.get("action") {
                        if let Some(kind @ ("action"|"bonus_action"|"reaction")) = string(a,"kind") {
                            t.effects.push(serde_json::json!({"kind":"combat_action","actionKind":kind,
                                "attackBonus":scaled(a,"attack_bonus",self.snap,level),"damage":string(a,"damage")}));
                        }
                    }
                    self.traits.push(t);
                }
            }
            "companion_resource" => {
                let Some(id) = string(&v,"id").filter(|s| !s.trim().is_empty() && s.chars().count() <= 60) else { return; };
                let Some(name) = string(&v,"name").filter(|s| !s.trim().is_empty() && s.chars().count() <= 60) else { return; };
                let Some(max) = scaled(&v,"maximum",self.snap,level).filter(|n| *n > 0) else { return; };
                let maximum = max.min(9999) as u32;
                let slot_level = v.get("slot_level").and_then(Value::as_u64).filter(|n| (1..=9).contains(n)).map(|n| n as u8);
                if self.play.resources.len() >= 30 || self.play.resources.iter().any(|r| r.id == id || (slot_level.is_some() && r.slot_level == slot_level)) { return; }
                let recovery = match string(&v,"recovery") { Some("short_rest") => CompanionRecovery::ShortRest, Some("long_rest") => CompanionRecovery::LongRest, Some("recharge") => CompanionRecovery::Recharge, _ => CompanionRecovery::Manual };
                let used = self.saved.resources.iter().find(|r| r.id == id && r.source.as_deref() == Some(&source)).map_or(0, |r| r.used.min(maximum));
                self.play.resources.push(CompanionResource { id:id.into(),name:name.into(),maximum,used,recovery,slot_level,source:Some(source),recharge_min:v.get("recharge_min").and_then(Value::as_u64).filter(|n| (1..=6).contains(n)).map(|n| n as u8) });
            }
            "companion_spell" => {
                let Some(id) = string(&v,"spell") else { return; };
                let Some(el) = self.hub.element(id).filter(|e| e.ty.eq_ignore_ascii_case("spell")) else { return; };
                let spell_level = el.setter_value("level").and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                let method = string(&v,"method").unwrap_or("at_will");
                let payment = if method == "resource" {
                    let Some(resource) = string(&v,"resource_id") else { return; };
                    let Some(cost) = scaled(&v,"cost",self.snap,level).filter(|n| (1..=9999).contains(n)) else { return; };
                    let cast_level = v.get("cast_level").and_then(Value::as_u64).unwrap_or(u64::from(spell_level));
                    if !(u64::from(spell_level)..=9).contains(&cast_level) { return; }
                    Some(CompanionSpellPayment {resource_id:resource.into(), cost:cost as u32,cast_level:cast_level as u8})
                } else { None };
                if !matches!(method,"at_will"|"slots"|"resource") { return; }
                let concentration = el.setter_value("isConcentration").is_some_and(|s| s.eq_ignore_ascii_case("true")) || el.setter_value("duration").is_some_and(|s| s.to_lowercase().contains("concentration"));
                if let Some(s) = self.play.spells.iter_mut().find(|s| s.id == id) {
                    if s.source.is_some() {
                        s.at_will |= method == "at_will";
                        s.uses_slots |= method == "slots";
                        if let Some(p) = payment { if s.payments.len() < 30 && !s.payments.iter().any(|x| x.resource_id == p.resource_id && x.cast_level == p.cast_level) { s.payments.push(p); } }
                    }
                } else if self.play.spells.len() < 100 {
                    self.play.spells.push(CompanionSpell {id:id.into(),name:el.name.clone(),level:spell_level,at_will:method=="at_will",uses_slots:method=="slots",concentration,payments:payment.into_iter().collect(),source:Some(source)});
                }
            }
            _ => {}
        }
    }
    fn group(&mut self, owner: &Element, level: u32, index: usize, rule: &CustomRule) {
        if !active(rule,self.snap,level,self.target) { return; }
        let v = Value::Object(rule.fields.clone());
        let Some(name) = string(&v,"name") else { return; };
        let Some(max) = scaled(&v,"maximum",self.snap,level) else { return; };
        let maximum = max.clamp(0,9999) as u32;
        let id = format!("{}#{}",owner.id,index);
        if self.play.improvement_groups.iter().any(|g| g.id == id) { return; }
        let selected = self.saved.improvement_choices.get(&id).cloned().unwrap_or_default();
        let mut g = CompanionImprovementGroup {id,name:name.into(),maximum,..Default::default()};
        let Some(options) = v.get("options").and_then(Value::as_array) else { return; };
        let mut seen = BTreeSet::new();
        for option in options.iter().filter_map(Value::as_str).take(100) {
            if !seen.insert(option) { continue; }
            let hub = self.hub;
            let Some(e) = hub.element(option) else { continue; };
            let cost = option_cost(e,string(&v,"budget").unwrap_or(name));
            let picked = selected.iter().any(|s| s == option);
            let eligible = requirement(self.snap,level,e.parse_requirements());
            if picked && eligible && cost <= maximum.saturating_sub(g.spent) {
                g.spent += cost;
                for (i,r) in e.rules.iter().enumerate() {
                    if let Rule::Custom(r) = r { self.grant(e,level,i,r); }
                }
            }
            g.options.push(CompanionImprovementOption {id:option.into(),name:e.name.clone(),cost,selected:picked,eligible});
        }
        self.play.improvement_groups.push(g);
    }
}
fn owner_level(snap: &Engine, e: &borealis_engine::snapshot::RegisteredElement) -> u32 {
    let mut current = Some(e);
    for _ in 0..snap.elements.len() {
        let Some(node) = current else { break; };
        if let Some(c) = snap.classes.iter().find(|c| c.class.as_ref().is_some_and(|cl| cl.id == node.element.id)) { return c.level; }
        current = node.parent.and_then(|id| snap.elements.iter().find(|x| x.index == id));
    }
    snap.level
}
pub(crate) fn project(hub: &ContentHub, snap: &Engine, target: &str, saved: &CompanionPlay) -> (CompanionPlay,Vec<CompanionTrait>) {
    let mut play = saved.clone();
    play.resources.retain(|r| r.source.is_none());
    play.spells.retain(|s| s.source.is_none());
    play.improvement_groups.clear();
    let mut p = Projection {hub,snap,target,saved,play,traits:Vec::new(),seen:BTreeSet::new()};
    for e in &snap.elements {
        if let Some(owner) = hub.element(&e.element.id) {
            for (i,r) in owner.rules.iter().enumerate() {
                if let Rule::Custom(r) = r { p.grant(owner,owner_level(snap,e),i,r); }
            }
        }
    }
    for e in &snap.elements {
        if let Some(owner) = hub.element(&e.element.id) {
            for (i,r) in owner.rules.iter().enumerate() {
                if let Rule::Custom(r) = r {
                    if r.kind == "companion_improvements" { p.group(owner,owner_level(snap,e),i,r); }
                }
            }
        }
    }
    (p.play,p.traits)
}
