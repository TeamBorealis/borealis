//! B-156: the feature summaries are measured once and choose exactly what rebuilding the whole
//! queue each round chose.

use super::FeatureView;
use crate::model_fixtures::{cleric_2014, with_sample_extras, wizard_2014, wizard_2024};
use crate::model_types::{FeatureData, FeatureGroup, GearItem, SheetData, SpellFactsMap};
use std::collections::HashSet;

type Pair = (
    borealis_character::Character,
    borealis_engine::CharacterSnapshot,
);

fn data(p: &Pair) -> SheetData {
    crate::sheet_data(&p.0, &p.1, &SpellFactsMap::new())
}

fn fixtures() -> Vec<SheetData> {
    vec![
        data(&wizard_2014()),
        data(&wizard_2024()),
        data(&cleric_2014()),
    ]
}

/// A character with `n_feats` long features and `n_items` items.
fn overflow(mut d: SheetData, n_feats: usize, n_items: usize) -> SheetData {
    for i in 0..n_feats {
        let para = "The creature must make a saving throw against the effect or be moved \
                    thirty feet in a direction of your choice, and you learn its name.";
        let long = i % 3 == 0;
        let text = if long {
            format!("{para}\n{para}\n{para}\n{para}\n{para} Feature {i} ends here.")
        } else {
            format!("Short feature {i}. {para}")
        };
        d.features.push(FeatureData {
            id: format!("ID_FEATURE_{i}"),
            name: format!("Synthetic feature number {i}"),
            group: [
                FeatureGroup::Class,
                FeatureGroup::Species,
                FeatureGroup::Feat,
                FeatureGroup::Other,
            ][i % 4],
            class: None,
            level: (i % 5 + 1) as u32,
            sources: Vec::new(),
            summary: format!("Feature {i} in short."),
            tables: Vec::new(),
            text,
            prerequisites_unmet: false,
        });
    }
    for i in 0..n_items {
        d.gear.items.push(GearItem {
            name: format!("Odd item number {i}"),
            quantity: (i % 7 + 1) as u32,
            weight: i as f64 / 4.0,
            equipped: if i % 5 == 0 {
                "worn".into()
            } else {
                String::new()
            },
            attuned: false,
            requires_attunement: false,
        });
    }
    d.story.treasure = (0..70)
        .map(|i| format!("Treasure line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    d
}

/// The queue's height as first written: every piece measured, in order.
fn queue_height(q: &std::collections::VecDeque<super::Piece>, k: f32, w: f32) -> f32 {
    q.iter().map(|p| super::height(p, k, w)).sum()
}

/// The summaries as first written (B-156): rebuild the whole queue each round. Kept here as the
/// reference the measured-once version must match exactly.
fn naive_summaries(d: &SheetData, k: f32, w: f32, col_h: f32) -> HashSet<usize> {
    use super::features_flow::{feature_piece, height, Piece};
    let mut chosen = HashSet::new();
    loop {
        if queue_height(
            &super::feature_queue(d, FeatureView::default(), &chosen, (k, w)),
            k,
            w,
        ) <= col_h - super::FIT_SLACK
        {
            return chosen;
        }
        let best = (0..d.features.len())
            .filter(|i| !chosen.contains(i) && d.features[*i].summary != d.features[*i].text)
            .filter(|i| !d.features[*i].summary.is_empty())
            .map(|i| {
                let full = height(&Piece::Feature(feature_piece(d, i, false)), k, w);
                let short = height(&Piece::Feature(feature_piece(d, i, true)), k, w);
                (i, full - short)
            })
            .filter(|(_, saving)| *saving > 0.5)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((i, _)) => {
                chosen.insert(i);
            }
            None => return chosen,
        }
    }
}

#[test]
fn summaries_measured_once_add_up_bit_for_bit_and_choose_the_same_features() {
    let mut cases: Vec<SheetData> = fixtures();
    cases.push(overflow(data(&wizard_2024()), 24, 0));
    cases.push(with_sample_extras(data(&wizard_2014())));
    for d in &cases {
        for (k, w) in [(1.0, 268.0), (0.93, 180.0)] {
            let heights = super::outline_heights(d, FeatureView::default(), k, w);
            let mut chosen = HashSet::new();
            for i in (0..d.features.len()).step_by(3) {
                chosen.insert(i);
                let fast = super::chosen_height(&heights, &chosen);
                let slow = queue_height(
                    &super::feature_queue(d, FeatureView::default(), &chosen, (k, w)),
                    k,
                    w,
                );
                assert_eq!(fast.to_bits(), slow.to_bits(), "{} chosen", chosen.len());
            }
            let full = queue_height(
                &super::feature_queue(d, FeatureView::default(), &HashSet::new(), (k, w)),
                k,
                w,
            );
            for col_h in [full * 0.3, full * 0.6, full * 0.9, full + 10.0] {
                assert_eq!(
                    super::choose_summaries(d, FeatureView::default(), (k, w), col_h),
                    naive_summaries(d, k, w, col_h),
                    "k {k} w {w} column {col_h}"
                );
            }
        }
    }
}
