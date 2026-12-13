//! The feats a feat slot of a category offers, shared by the engine (`select_feat` rules of
//! bundled and homebrew content) and the 5etools importer, so a slot offers the same feats
//! whichever way its content arrived.

/// The categories a feat slot of `category` also offers. The 2024 Ability Score Improvement and
/// Epic Boon features give "the ... feat or another feat of your choice for which you qualify"
/// (GitHub #97): a General slot also offers Origin feats, which have no prerequisite, and an Epic
/// Boon slot General and Origin feats. Each feat's own prerequisites still apply. Fighting Style
/// feats need the Fighting Style feature, which their content does not test, so they keep their
/// own slots.
#[must_use]
pub fn feat_slot_categories(category: &str) -> Vec<&str> {
    let also: &[&'static str] = match category {
        "General" => &["Origin"],
        "Epic Boon" => &["General", "Origin"],
        _ => &[],
    };
    std::iter::once(category)
        .chain(also.iter().copied())
        .collect()
}

/// The `supports` filter of a feat slot of `category`: its categories' `<Category> Feat` tags,
/// joined with `||`.
#[must_use]
pub fn feat_slot_supports(category: &str) -> String {
    feat_slot_categories(category)
        .into_iter()
        .map(|c| format!("{c} Feat"))
        .collect::<Vec<_>>()
        .join("||")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_and_epic_boon_slots_also_offer_the_feats_one_qualifies_for() {
        assert_eq!(feat_slot_supports("General"), "General Feat||Origin Feat");
        assert_eq!(
            feat_slot_supports("Epic Boon"),
            "Epic Boon Feat||General Feat||Origin Feat"
        );
        assert_eq!(feat_slot_supports("Origin"), "Origin Feat");
        assert_eq!(feat_slot_supports("Fighting Style"), "Fighting Style Feat");
    }
}
