//! Label short forms (spec §7 rule 11): column headers, field labels and small tags never break
//! mid-word. A label that does not fit its cell switches to its short form; as a last resort it
//! ends in an ellipsis. Every label the composer draws has an entry here (a test checks it).

use crate::fonts::Style;
use crate::layout::grid::{tracked_width, truncate};

/// `(label, short form)` for every caps label of the sheet.
pub(crate) const LABELS: &[(&str, &str)] = &[
    // Attacks
    ("NAME", "NAME"),
    ("HIT / DC", "HIT"),
    ("DAMAGE & TYPE", "DMG"),
    ("RANGE, PROPERTIES, MASTERY", "RANGE"),
    ("RANGE, NOTES", "RANGE"),
    ("MASTERY", "MAST."),
    // Limited uses
    ("FEATURE", "FEAT."),
    ("USES", "USES"),
    ("RECHARGE", "RECH."),
    // Abilities
    ("STR", "STR"),
    ("DEX", "DEX"),
    ("CON", "CON"),
    ("INT", "INT"),
    ("WIS", "WIS"),
    ("CHA", "CHA"),
    ("SKILLS", "SKILLS"),
    ("INSPIRATION", "INSP."),
    ("PROFICIENCY BONUS", "PROF."),
    ("PASSIVE WISDOM (PERCEPTION)", "PASSIVE"),
    // Header
    ("RULES", "RULES"),
    ("PLAYER", "PLAYER"),
    ("XP", "XP"),
    ("LEVEL", "LV"),
    ("NEXT", "NEXT"),
    // Combat stats and vitals
    ("PROFICIENCY", "PROF."),
    ("INITIATIVE", "INIT."),
    ("SPEED", "SPD"),
    ("SIZE", "SIZE"),
    ("PASSIVE PERC.", "PASS."),
    ("HEROIC INSP.", "INSP."),
    ("ARMOR CLASS", "AC"),
    ("SHIELD", "SHLD"),
    ("HIT POINTS", "HP"),
    ("MAXIMUM", "MAX"),
    ("CURRENT", "CUR."),
    ("TEMPORARY", "TEMP"),
    ("HIT DICE", "HD"),
    ("SPENT", "SPENT"),
    ("DEATH SAVES", "DEATH"),
    ("SUCCESSES", "SUCC."),
    ("FAILURES", "FAIL."),
    ("EXHAUSTION", "EXH."),
    // Gear
    ("QTY", "Q"),
    ("ITEM", "ITEM"),
    ("WEIGHT", "WT"),
    ("EQUIPPED", "EQ."),
    ("CP", "CP"),
    ("SP", "SP"),
    ("EP", "EP"),
    ("GP", "GP"),
    ("PP", "PP"),
    ("CARRIED", "CARR."),
    ("CAPACITY", "CAP."),
    // Spells
    ("ATK BONUS", "ATK"),
    ("SPELLCASTING CLASS", "CLASS"),
    ("SPELLCASTING ABILITY", "ABILITY"),
    ("SPELL SAVE DC", "SAVE DC"),
    ("SPELL ATTACK BONUS", "ATTACK"),
    ("HIT POINT MAXIMUM", "HP MAX"),
    ("CURRENT HIT POINTS", "CURRENT HP"),
    ("TEMPORARY HIT POINTS", "TEMP HP"),
    ("PROFICIENCY BONUS", "PROF. BONUS"),
    ("HEROIC INSPIRATION", "INSPIRATION"),
    ("DAMAGE/TYPE", "DMG"),
    ("MODIFIER", "MOD"),
    ("PREPARED", "PREP."),
    ("SPELLS", "SPELLS"),
    ("CASTER LEVEL", "LV"),
    ("SPELL SLOTS, ALL CLASSES", "SLOTS"),
    ("LV", "LV"),
    ("SPELL", "SPELL"),
    ("TIME", "TIME"),
    ("RANGE", "RNG"),
    ("EFFECT", "EFF."),
    ("SOURCE", "SRC"),
    ("C R M", "CRM"),
    ("CONTINUED", "CONT."),
    // Story
    ("PORTRAIT", "PORTR."),
    ("GENDER", "GENDER"),
    ("AGE", "AGE"),
    ("HEIGHT", "HT"),
    ("EYES", "EYES"),
    ("SKIN", "SKIN"),
    ("HAIR", "HAIR"),
    ("DEITY", "DEITY"),
    ("ALIGNMENT", "ALIGN."),
    ("PERSONALITY TRAITS", "TRAITS"),
    ("IDEALS", "IDEALS"),
    ("BONDS", "BONDS"),
    ("FLAWS", "FLAWS"),
];

/// The short form of a known label.
pub(crate) fn short_form(label: &str) -> Option<&'static str> {
    LABELS.iter().find(|(l, _)| *l == label).map(|(_, s)| *s)
}

/// The label to draw in `max` points at caps size `size`: the label, else its short form, else
/// the short form cut with an ellipsis (never a broken word on a second line).
pub(crate) fn fit_label(label: &str, size: f32, max: f32) -> String {
    let fits = |t: &str| tracked_width(Style::SansBold, t, size) <= max;
    if fits(label) {
        return label.to_string();
    }
    let short = short_form(label).unwrap_or(label);
    if fits(short) {
        return short.to_string();
    }
    truncate(Style::SansBold, short, size, max)
}
