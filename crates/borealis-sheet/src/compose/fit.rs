//! The fit search (spec §7 rule 3): the largest text size, in 0.1 pt steps from the base size
//! down to the block's minimum (never below the 5.5 pt floor), at which the content fits.

use crate::sheet_layout::TEXT_FLOOR_PT;

/// Size step of the search, in points.
pub(crate) const STEP: f32 = 0.1;

/// The candidate sizes from `base` down to `min`, largest first.
pub(crate) fn candidates(base: f32, min: f32) -> Vec<f32> {
    let min = min.max(TEXT_FLOOR_PT).min(base);
    let steps = ((base - min) / STEP + 1e-3).floor() as usize;
    let mut out: Vec<f32> = (0..=steps)
        .map(|i| ((base - i as f32 * STEP) * 10.0).round() / 10.0)
        .collect();
    if out.last().is_some_and(|l| *l > min + 1e-3) {
        out.push(min);
    }
    out
}

/// The largest size at which `fits` holds, searching `base` first, then (when `shrink`) a binary
/// search over the smaller candidates (fitting is monotone in the size). `None` when even the
/// smallest size does not fit.
pub(crate) fn largest(
    base: f32,
    min: f32,
    shrink: bool,
    mut fits: impl FnMut(f32) -> bool,
) -> Option<f32> {
    let sizes = candidates(base, min);
    if fits(sizes[0]) {
        return Some(sizes[0]);
    }
    if !shrink || sizes.len() == 1 {
        return None;
    }
    let last = sizes.len() - 1;
    if !fits(sizes[last]) {
        return None;
    }
    // sizes[lo] does not fit, sizes[hi] fits.
    let (mut lo, mut hi) = (0, last);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(sizes[mid]) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(sizes[hi])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_step_down_in_tenths_to_the_minimum() {
        let c = candidates(7.4, 7.0);
        assert_eq!(c, vec![7.4, 7.3, 7.2, 7.1, 7.0]);
    }

    #[test]
    fn candidates_never_go_below_the_floor() {
        let c = candidates(7.4, 3.0);
        assert_eq!(*c.last().unwrap(), TEXT_FLOOR_PT);
        assert!(c.iter().all(|s| *s >= TEXT_FLOOR_PT));
    }

    #[test]
    fn largest_finds_the_biggest_fitting_size() {
        for limit in [7.4_f32, 7.0, 6.3, 5.5] {
            let got = largest(7.4, 5.5, true, |s| s <= limit + 1e-4);
            assert_eq!(got, Some(limit), "limit {limit}");
        }
    }

    #[test]
    fn largest_is_none_when_nothing_fits_or_shrinking_is_off() {
        assert_eq!(largest(7.4, 5.5, true, |s| s < 5.0), None);
        assert_eq!(largest(7.4, 5.5, false, |s| s < 7.0), None);
        assert_eq!(largest(7.4, 5.5, false, |_| true), Some(7.4));
    }

    #[test]
    fn largest_probes_few_sizes() {
        let mut probes = 0;
        let _ = largest(7.4, 5.5, true, |s| {
            probes += 1;
            s <= 6.0
        });
        assert!(probes <= 7, "{probes} probes");
    }
}
