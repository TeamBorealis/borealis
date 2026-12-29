//! Shared point budgets for selection slots.

use crate::graph::{Graph, NodeId};
use crate::snapshot::SelectionBudgetSnapshot;
use crate::universe::UElem;
use borealis_content::rules::CustomRule;
use borealis_content::{Element, Rule};
use serde_json::Value;

/// Point cost of an element in a named budget (one when it has no explicit cost rule).
#[must_use]
pub fn cost(element: &Element, budget: &str) -> i32 {
    element.rules.iter().find_map(|rule| {
        let Rule::Custom(custom) = rule else { return None };
        if custom.kind != "selection_cost"
            || custom.fields.get("budget").and_then(Value::as_str) != Some(budget)
        {
            return None;
        }
        custom.fields
            .get("cost")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0)
    }).unwrap_or(1)
}

fn field_str<'a>(rule: &'a CustomRule, field: &str) -> Option<&'a str> {
    rule.fields.get(field).and_then(Value::as_str)
}

fn maximum_value(graph: &Graph<'_>, owner: NodeId, rule: &CustomRule) -> Option<i32> {
    let value = rule.fields.get("maximum")?;
    if let Some(n) = value.as_i64() {
        return i32::try_from(n).ok().map(|n| n.max(0));
    }
    let source = value.as_str()?.trim();
    if let Ok(n) = source.parse::<i32>() {
        return Some(n.max(0));
    }
    if source.eq_ignore_ascii_case("class_level") || source.eq_ignore_ascii_case("owner_level") {
        return Some(i32::try_from(graph.mgr_level(graph.nodes[owner].mgr)).unwrap_or(i32::MAX));
    }
    if source.eq_ignore_ascii_case("level") || source.eq_ignore_ascii_case("total_level") {
        return Some(i32::try_from(graph.total_level()).unwrap_or(i32::MAX));
    }
    if let Some(class) = source.strip_prefix("class:") {
        return graph.class_levels.get(&class.trim().to_lowercase()).copied().map(|n| n.max(0));
    }
    if let Some(stat) = source.strip_prefix("stat:") {
        return graph.stat_sums.get(&stat.trim().to_lowercase()).copied().map(|n| n.max(0));
    }
    let key = source.to_lowercase();
    graph.class_levels.get(&key).copied()
        .or_else(|| graph.stat_sums.get(&key).copied())
        .map(|n| n.max(0))
}

/// Sum every active declaration of a named budget. Separate features can contribute
/// points to the same pool; a malformed declaration makes the pool invalid rather than
/// silently removing its limit.
fn maximum(graph: &Graph<'_>, name: &str) -> Option<i32> {
    let mut found = false;
    let mut total = 0_i32;
    for node in graph.preorder() {
        let n = &graph.nodes[node];
        for rule in &n.e.el.rules {
            let Rule::Custom(custom) = rule else { continue };
            if custom.kind != "selection_budget"
                || field_str(custom, "name") != Some(name)
                || !crate::rule_view::rule_live(graph, node, custom)
            {
                continue;
            }
            found = true;
            let contribution = maximum_value(graph, node, custom)?;
            total = total.saturating_add(contribution);
        }
    }
    found.then_some(total)
}

/// Explain why a selection budget cannot be enforced. This is attached to the affected slot
/// so an unknown pool or an unreadable maximum is visible to the player.
pub fn problem(graph: &Graph<'_>, owner: NodeId, slot_index: usize) -> Option<String> {
    let n = &graph.nodes[owner];
    let Rule::Select(select) = &n.e.el.rules[n.slots[slot_index].rule] else {
        return None;
    };
    let name = select.budget.as_deref()?;
    let mut found = false;
    for node in graph.preorder() {
        let element = &graph.nodes[node];
        for rule in &element.e.el.rules {
            let Rule::Custom(custom) = rule else { continue };
            if custom.kind != "selection_budget"
                || field_str(custom, "name") != Some(name)
                || !crate::rule_view::rule_live(graph, node, custom)
            {
                continue;
            }
            found = true;
            if maximum_value(graph, node, custom).is_none() {
                return Some(format!(
                    "Selection budget '{name}' has an unreadable maximum or an unknown class/stat reference."
                ));
            }
        }
    }
    (!found).then(|| format!("Selection budget '{name}' is not declared by an active feature."))
}

fn spent(graph: &Graph<'_>, name: &str, exclude: Option<(NodeId, usize)>) -> i32 {
    let mut total = 0_i32;
    for owner in graph.preorder() {
        let n = &graph.nodes[owner];
        for (slot_index, slot) in n.slots.iter().enumerate() {
            if exclude == Some((owner, slot_index)) {
                continue;
            }
            let Rule::Select(select) = &n.e.el.rules[slot.rule] else { continue };
            if select.budget.as_deref() != Some(name) {
                continue;
            }
            if let Some(chosen) = slot.chosen {
                total = total.saturating_add(cost(&graph.nodes[chosen].e.el, name));
            }
        }
    }
    total
}

/// Is a candidate affordable in this slot, excluding the slot's current pick when replacing it?
#[must_use]
pub fn choice_fits(graph: &Graph<'_>, owner: NodeId, slot_index: usize, candidate: &UElem) -> bool {
    let n = &graph.nodes[owner];
    let Rule::Select(select) = &n.e.el.rules[n.slots[slot_index].rule] else { return true };
    let Some(name) = select.budget.as_deref() else { return true };
    let Some(maximum) = maximum(graph, name) else { return false };
    spent(graph, name, Some((owner, slot_index)))
        .saturating_add(cost(&candidate.el, name)) <= maximum
}

/// Budget summary for one slot; all slots sharing the name report the same accounting.
#[must_use]
pub fn snapshot(graph: &Graph<'_>, owner: NodeId, slot_index: usize) -> Option<SelectionBudgetSnapshot> {
    let n = &graph.nodes[owner];
    let Rule::Select(select) = &n.e.el.rules[n.slots[slot_index].rule] else { return None };
    let name = select.budget.as_deref()?;
    let maximum = maximum(graph, name)?;
    let spent = spent(graph, name, None);
    Some(SelectionBudgetSnapshot {
        name: name.to_string(),
        maximum,
        spent,
        remaining: maximum.saturating_sub(spent),
        exceeded: spent > maximum,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn selection_cost_defaults_to_one_and_can_be_budget_specific() {
        let mut element = Element::new("ID_TEST", "Test", "Option", "Test");
        assert_eq!(cost(&element, "pool_a"), 1);
        element.rules.push(Rule::Custom(CustomRule {
            kind: "selection_cost".into(),
            fields: json!({"budget": "pool_a", "cost": 3}).as_object().unwrap().clone(),
        }));
        assert_eq!(cost(&element, "pool_a"), 3);
        assert_eq!(cost(&element, "pool_b"), 1);
    }
}
