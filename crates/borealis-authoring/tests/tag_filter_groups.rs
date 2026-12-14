//! GitHub #111 / #112: a select's "From" filter keeps the groups the creator built. The text the builder writes reads
//! back into the same groups (a group of one test included), and the engine offers exactly what the groups say: a
//! companion choice "Any of: Small" plus "None of: Humanoid" offers a small beast and never a small humanoid, in
//! either order of the groups.

use borealis_authoring::expr_build::tag_filter::{TagFilter, TagFilterLanguage, TagRow};
use borealis_authoring::expr_build::{Built, ExprLanguage, ExprValue, GroupMode, Node};
use borealis_content::expr::SupportsExpr;
use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::state::Choice;
use borealis_engine::Engine;
use serde_json::{json, Value};
use std::path::Path;

type N = Node<TagRow>;

fn tag(t: &str) -> N {
    Node::row(TagRow::Tag { tag: t.into() })
}

fn group(mode: GroupMode, items: Vec<N>) -> N {
    Node::group(mode, items)
}

fn filter(root: N) -> TagFilter {
    TagFilter {
        specific: false,
        root,
    }
}

fn read(text: &str) -> TagFilter {
    match TagFilterLanguage::parse(text, &()) {
        Built::Model { model } => model,
        Built::Kept { reason, .. } => panic!("{text:?} kept: {reason}"),
    }
}

/// The text the form writes for a new value of `m`, and what reopening the form shows.
fn save_and_reopen(m: &TagFilter) -> (String, TagFilter) {
    let text = ExprValue::new(m.clone()).text::<TagFilterLanguage>(&());
    let again = ExprValue::<TagFilter>::read::<TagFilterLanguage>(&text, &());
    let Built::Model { model } = again.value else {
        panic!("{text:?} kept")
    };
    (text, model)
}

fn small_not_humanoid() -> [TagFilter; 2] {
    let any = group(GroupMode::Any, vec![tag("Small")]);
    let none = group(GroupMode::None, vec![tag("Humanoid")]);
    [
        filter(group(GroupMode::All, vec![any.clone(), none.clone()])),
        filter(group(GroupMode::All, vec![none, any])),
    ]
}

#[test]
fn issue_112_sibling_groups_come_back_after_saving_in_either_order() {
    for m in small_not_humanoid() {
        let (text, again) = save_and_reopen(&m);
        assert_eq!(again, m, "{text}");
        assert_eq!(TagFilterLanguage::render(&again, &()), text, "fixed point");
    }
}

#[test]
fn issue_112_a_group_inside_a_group_comes_back_too() {
    let nested = [
        // "Add group" pressed inside the first group: the second group is part of it
        group(
            GroupMode::Any,
            vec![tag("Small"), group(GroupMode::None, vec![tag("Humanoid")])],
        ),
        group(
            GroupMode::None,
            vec![tag("Humanoid"), group(GroupMode::Any, vec![tag("Small")])],
        ),
    ];
    for inner in nested {
        let m = filter(group(GroupMode::All, vec![inner]));
        let (text, again) = save_and_reopen(&m);
        assert_eq!(again, m, "{text}");
    }
}

#[test]
fn a_lone_none_of_group_reopens_under_an_all_of_root() {
    // reopened as the root itself, a test added at the top would land inside the None of group and be negated
    let m = filter(group(
        GroupMode::All,
        vec![group(GroupMode::None, vec![tag("Humanoid")])],
    ));
    let (text, again) = save_and_reopen(&m);
    assert_eq!(text, "!Humanoid");
    assert_eq!(again, m);
    assert_eq!(
        read("!(Humanoid||Undead)").root,
        group(
            GroupMode::All,
            vec![group(GroupMode::None, vec![tag("Humanoid"), tag("Undead")])]
        )
    );
}

#[test]
fn stored_text_keeps_its_spelling_and_its_groups() {
    for text in [
        "$(spellcasting:list),(1||2||3)",
        "Beast,(Tiny||Small||Medium),(1/4||1/8||0)",
        "(Cleric||Druid||Wizard), $(spellcasting:slots)||0",
        "Small, !Humanoid",
        "A||B&&C",
        "(0)||($(spellcasting:slots))",
    ] {
        let v = ExprValue::<TagFilter>::read::<TagFilterLanguage>(text, &());
        assert_eq!(
            v.text::<TagFilterLanguage>(&()),
            text,
            "an unchanged value keeps its text"
        );
        let Built::Model { model } = &v.value else {
            panic!("{text}")
        };
        let written = TagFilterLanguage::render(model, &());
        assert_eq!(read(&written), *model, "{text} -> {written}");
        assert_eq!(
            SupportsExpr::parse(&written).unwrap().unwrap().root(),
            SupportsExpr::parse(text).unwrap().unwrap().root(),
            "{text} -> {written} means the same"
        );
    }
}

/// What a tree means for an element with `tags` (`None`: no tests at all).
fn holds(node: &N, tags: &[&str]) -> Option<bool> {
    match node {
        Node::Row {
            row: TagRow::Tag { tag },
        } => Some(tags.contains(&tag.as_str())),
        Node::Row { .. } => unreachable!("tag rows only"),
        Node::Group { mode, items } => {
            let v: Vec<bool> = items.iter().filter_map(|i| holds(i, tags)).collect();
            (!v.is_empty()).then(|| match mode {
                GroupMode::All => v.iter().all(|b| *b),
                GroupMode::Any => v.iter().any(|b| *b),
                GroupMode::None => !v.iter().any(|b| *b),
            })
        }
    }
}

fn eval_text(text: &str, tags: &[&str]) -> bool {
    fn go(
        e: &borealis_content::expr::BoolExpr<borealis_content::expr::SupportsLeaf>,
        tags: &[&str],
    ) -> bool {
        use borealis_content::expr::{BoolExpr, SupportsLeaf};
        match e {
            BoolExpr::Leaf(SupportsLeaf::Tag(t)) => tags.contains(&t.as_str()),
            BoolExpr::Leaf(SupportsLeaf::Dynamic(_)) => unreachable!(),
            BoolExpr::Not(i) => !go(i, tags),
            BoolExpr::And(items) => items.iter().all(|i| go(i, tags)),
            BoolExpr::Or(items) => items.iter().any(|i| go(i, tags)),
        }
    }
    SupportsExpr::parse(text)
        .unwrap()
        .is_none_or(|e| go(e.root(), tags))
}

/// A one-test All of group writes the same text as a one-test Any of group (`(A)`), and reads back as Any of (the
/// mode "Add group" starts with); both mean the test itself.
fn shown(node: &N) -> N {
    match node {
        Node::Row { .. } => node.clone(),
        Node::Group { mode, items } => {
            let mode = if *mode == GroupMode::All && items.len() == 1 {
                GroupMode::Any
            } else {
                *mode
            };
            group(mode, items.iter().map(shown).collect())
        }
    }
}

const MODES: [GroupMode; 3] = [GroupMode::All, GroupMode::Any, GroupMode::None];
const TAG_SETS: [&[&str]; 8] = [
    &[],
    &["A"],
    &["B"],
    &["C"],
    &["A", "B"],
    &["A", "C"],
    &["B", "C"],
    &["A", "B", "C"],
];

#[test]
fn every_mix_of_all_any_and_none_groups_round_trips_in_both_orders() {
    let mut cases = 0;
    for first_mode in MODES {
        for second_mode in MODES {
            for first_len in 1..=2 {
                for second_len in 1..=2 {
                    let first = group(
                        first_mode,
                        (0..first_len).map(|i| tag(["A", "B"][i])).collect(),
                    );
                    let second = group(
                        second_mode,
                        (0..second_len).map(|i| tag(["C", "B"][i])).collect(),
                    );
                    let mut trees = Vec::new();
                    for root in [GroupMode::All, GroupMode::Any] {
                        trees.push(group(root, vec![first.clone(), second.clone()]));
                        trees.push(group(root, vec![second.clone(), first.clone()]));
                        // the second group added inside the first, and the other way round
                        let mut inside = first.clone();
                        if let Node::Group { items, .. } = &mut inside {
                            items.push(second.clone());
                        }
                        trees.push(group(root, vec![inside]));
                        let mut inside = second.clone();
                        if let Node::Group { items, .. } = &mut inside {
                            items.insert(0, first.clone());
                        }
                        trees.push(group(root, vec![tag("D"), inside]));
                    }
                    for root in trees {
                        let m = filter(root);
                        let (text, again) = save_and_reopen(&m);
                        let root_shown = match shown(&m.root) {
                            // the root's own mode is never rewritten: a root of one item reads as All of
                            Node::Group { items, .. } if items.len() == 1 => {
                                group(GroupMode::All, items)
                            }
                            other => other,
                        };
                        assert_eq!(again.root, root_shown, "{text}");
                        assert_eq!(TagFilterLanguage::render(&again, &()), text, "fixed point");
                        for tags in TAG_SETS {
                            let tags = [tags, &["D"][..]].concat();
                            assert_eq!(
                                eval_text(&text, &tags),
                                holds(&m.root, &tags).unwrap_or(true),
                                "{text} for {tags:?}"
                            );
                        }
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 288);
}

// ------------------------------------------------------------------ the engine offers what the groups say

fn companion(id: &str, name: &str, ty: &str, size: &str) -> Value {
    json!({"id": id, "name": name, "type": "Companion", "source": "Test", "setters": [
        {"name": "type", "value": ty}, {"name": "size", "value": size}, {"name": "challenge", "value": "1/4"},
        {"name": "strength", "value": "8"}, {"name": "dexterity", "value": "14"},
        {"name": "constitution", "value": "10"}, {"name": "intelligence", "value": "10"},
        {"name": "wisdom", "value": "10"}, {"name": "charisma", "value": "10"},
        {"name": "alignment", "value": "Neutral"}, {"name": "ac", "value": "12"}]})
}

fn companion_options(supports: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let elements = vec![
        json!({"id": "ID_T_KEEPER", "name": "Tkeeper", "type": "Class", "source": "Test",
               "setters": [{"name": "hd", "value": "d8"}], "rules": [
            {"kind": "select", "type": "Companion", "name": "Companion", "supports": supports, "level": 1}]}),
        companion(
            "ID_T_COMP_SMALL_HUMANOID",
            "Little Squire",
            "Humanoid",
            "Small",
        ),
        companion("ID_T_COMP_SMALL_BEAST", "Little Fox", "Beast", "Small"),
        companion("ID_T_COMP_MEDIUM_BEAST", "Big Hound", "Beast", "Medium"),
    ];
    let file: ContentFile = serde_json::from_value(
        json!({"format": "borealis-content/1", "ruleset": "dnd2014", "elements": elements}),
    )
    .expect("synthetic content");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .expect("bundled pack")
        .add_file("synthetic.json", PackOrigin::Core, file)
        .build();
    let e = Engine::new(&store);
    let s = commands::new_character(&e, Ruleset::Dnd2014);
    let key = slot_key(&e.derive(&s), "ID_LEVEL_1", "Class", 1).expect("class slot");
    let s = commands::select(&e, &s, &key, Choice::Element("ID_T_KEEPER".into()))
        .expect("class")
        .state;
    e.derive(&s)
        .slots
        .iter()
        .find(|slot| slot.name == "Companion")
        .expect("companion slot")
        .options
        .iter()
        .map(|o| o.id.clone())
        .filter(|id| id.starts_with("ID_T_COMP_"))
        .collect()
}

#[test]
fn issue_111_the_engine_offers_small_companions_that_are_not_humanoid_in_either_order() {
    for m in small_not_humanoid() {
        let (text, _) = save_and_reopen(&m);
        assert_eq!(
            companion_options(&text),
            ["ID_T_COMP_SMALL_BEAST"],
            "{text}"
        );
    }
}
