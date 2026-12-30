//! The block catalogue (spec §6): every block kind, its arrangements and their comfortable sizes.
//!
//! Kind and arrangement ids are the strings stored in layout files. Arrangement ids that start with
//! `classic` belong to the Classic family (§6.1): a Classic-style layout prefers them when blocks adapt.

/// How a block reacts when its content is larger than the block (§6, "Fit").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockFit {
    /// A list: shrinks to fit (if allowed), then continues in the next block of its chain or on a
    /// continuation page.
    Flow,
    /// A fixed set of values: shrinks to fit, else prints whole on the continuation page.
    Whole,
    /// Fills its box and never overflows (write-in lines).
    Fill,
}

/// Palette group of a block kind (§11.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockGroup {
    /// Header, abilities, saves, skills, passives, stats, vitals.
    Core,
    /// Attacks, features, uses, senses, proficiencies, conditions.
    CombatAndFeatures,
    /// Spellcasting and spell lists.
    Spells,
    /// Equipment, attunement, coins.
    Gear,
    /// Portrait, appearance, personality, story text, notes, companion.
    Story,
}

/// The default frame style of a block kind (§6: Open, Card, Line, Classic).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// Open heading with the design's heading mark and a rule (today's look for lists).
    Open,
    /// An outlined box with a slightly heavier rule.
    Card,
    /// A plain thin outline.
    Line,
    /// A plain rounded box with the caption below (§6.1).
    Classic,
}

impl Frame {
    /// The id stored in layout files.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Frame::Open => "open",
            Frame::Card => "card",
            Frame::Line => "line",
            Frame::Classic => "classic",
        }
    }

    /// Parse a stored frame id; `None` for an id this version does not know.
    #[must_use]
    pub fn parse(id: &str) -> Option<Frame> {
        [Frame::Open, Frame::Card, Frame::Line, Frame::Classic]
            .into_iter()
            .find(|f| f.id() == id)
    }
}

/// One arrangement of a block kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrangement {
    /// Id stored in layout files.
    pub id: &'static str,
    /// Name shown in the arrangement picker.
    pub name: &'static str,
    /// Comfortable width in cells: everything shows at the base text size.
    pub w: u8,
    /// Comfortable height in cells.
    pub h: u8,
}

impl Arrangement {
    /// Whether this arrangement belongs to the Classic family (§6.1).
    #[must_use]
    pub fn is_classic(&self) -> bool {
        self.id.starts_with("classic")
    }
}

/// One block kind of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockKind {
    /// Id stored in layout files.
    pub id: &'static str,
    /// Name shown in the palette.
    pub name: &'static str,
    /// Palette group.
    pub group: BlockGroup,
    /// Overflow behaviour.
    pub fit: BlockFit,
    /// Blocks of the kind chain: a second one goes on where the first stopped. Any kind may be placed
    /// more than once (GitHub #142); a copy of one that does not chain shows everything again.
    pub repeat: bool,
    /// A core kind: removing its last block leaves content off the sheet (§11.3).
    pub core: bool,
    /// Default frame.
    pub frame: Frame,
    /// Default heading; `None` = no heading row.
    pub title: Option<&'static str>,
    /// Arrangements; the first is the default.
    pub arrangements: &'static [Arrangement],
}

impl BlockKind {
    /// The default arrangement (the first one).
    #[must_use]
    pub fn default_arrangement(&self) -> &'static Arrangement {
        &self.arrangements[0]
    }

    /// The arrangement with this id, if the kind has one.
    #[must_use]
    pub fn arrangement(&self, id: &str) -> Option<&'static Arrangement> {
        self.arrangements.iter().find(|a| a.id == id)
    }
}

const fn arr(id: &'static str, name: &'static str, w: u8, h: u8) -> Arrangement {
    Arrangement { id, name, w, h }
}

/// Every block kind, in palette order.
pub const CATALOGUE: &[BlockKind] = &[
    BlockKind {
        id: "header",
        name: "Character header",
        group: BlockGroup::Core,
        fit: BlockFit::Whole,
        repeat: true,
        core: true,
        frame: Frame::Open,
        title: None,
        arrangements: &[
            arr("full", "Full", 6, 5),
            arr("slim", "Slim strip", 6, 3),
            arr("classic", "Classic: name box + details", 12, 5),
        ],
    },
    BlockKind {
        id: "abilities",
        name: "Ability scores",
        group: BlockGroup::Core,
        fit: BlockFit::Whole,
        repeat: false,
        core: true,
        frame: Frame::Open,
        title: None,
        arrangements: &[
            arr("nested", "Column with skills nested", 4, 43),
            arr("column", "Column, saves only", 3, 33),
            arr("row", "Row of six", 12, 5),
            arr("grid", "Grid 3 x 2", 6, 10),
            arr("classic", "Classic: score boxes", 2, 36),
        ],
    },
    BlockKind {
        id: "saves",
        name: "Saving throws",
        group: BlockGroup::Core,
        fit: BlockFit::Flow,
        repeat: false,
        core: false,
        frame: Frame::Open,
        title: Some("Saving throws"),
        arrangements: &[
            arr("column", "Column", 3, 8),
            arr("two-rows", "Two rows", 6, 4),
            arr("classic", "Classic: bubbles", 3, 8),
        ],
    },
    BlockKind {
        id: "skills",
        name: "Skills",
        group: BlockGroup::Core,
        fit: BlockFit::Flow,
        repeat: false,
        core: true,
        frame: Frame::Open,
        title: Some("Skills"),
        arrangements: &[
            arr("one-column", "1 column", 3, 20),
            arr("two-columns", "2 columns", 6, 11),
            arr("three-columns", "3 columns", 9, 8),
            arr("classic", "Classic: bubbles, value first", 3, 21),
        ],
    },
    BlockKind {
        id: "passives",
        name: "Passive scores",
        group: BlockGroup::Core,
        fit: BlockFit::Flow,
        repeat: false,
        core: false,
        frame: Frame::Line,
        title: Some("Passive scores"),
        arrangements: &[
            arr("list", "List", 3, 4),
            arr("classic", "Classic: pill", 3, 3),
        ],
    },
    BlockKind {
        id: "stats",
        name: "Combat stats",
        group: BlockGroup::Core,
        fit: BlockFit::Whole,
        repeat: false,
        core: false,
        frame: Frame::Open,
        title: None,
        arrangements: &[
            arr("row", "Row", 6, 4),
            arr("grid", "Grid 3 x 2", 4, 7),
            arr("classic", "Classic: inspiration + proficiency", 3, 4),
        ],
    },
    BlockKind {
        id: "vitals",
        name: "Vitals",
        group: BlockGroup::Core,
        fit: BlockFit::Whole,
        repeat: false,
        core: true,
        frame: Frame::Open,
        title: None,
        arrangements: &[
            arr("row", "One row", 6, 7),
            arr("stacked", "Stacked", 4, 16),
            arr("classic", "Classic: AC/initiative/speed, HP, dice", 3, 18),
        ],
    },
    BlockKind {
        id: "attacks",
        name: "Attacks",
        group: BlockGroup::CombatAndFeatures,
        fit: BlockFit::Flow,
        repeat: true,
        core: true,
        frame: Frame::Open,
        title: Some("Weapons & damage cantrips"),
        arrangements: &[
            arr("full", "Full table", 6, 5),
            arr("compact", "Name, hit, damage", 3, 5),
            arr("classic", "Classic: name, bonus, damage + notes", 3, 10),
        ],
    },
    BlockKind {
        id: "features",
        name: "Features & traits",
        group: BlockGroup::CombatAndFeatures,
        fit: BlockFit::Flow,
        repeat: true,
        core: true,
        frame: Frame::Open,
        title: Some("Features & traits"),
        arrangements: &[
            arr("full", "Full text", 4, 8),
            arr("summary", "One-line summary", 3, 6),
            arr("names", "Names only", 3, 4),
        ],
    },
    BlockKind {
        id: "uses",
        name: "Limited uses",
        group: BlockGroup::CombatAndFeatures,
        fit: BlockFit::Flow,
        repeat: true,
        core: false,
        frame: Frame::Open,
        title: Some("Limited uses"),
        arrangements: &[arr("table", "Table", 4, 8)],
    },
    BlockKind {
        id: "actions",
        name: "Actions by type",
        group: BlockGroup::CombatAndFeatures,
        fit: BlockFit::Flow,
        repeat: true,
        core: false,
        frame: Frame::Open,
        title: None,
        arrangements: &[
            arr("summary", "Name and summary", 4, 14),
            arr("names", "Names only", 3, 8),
        ],
    },
    BlockKind {
        id: "trackers",
        name: "My trackers",
        group: BlockGroup::CombatAndFeatures,
        fit: BlockFit::Flow,
        repeat: true,
        core: false,
        frame: Frame::Open,
        title: Some("Trackers"),
        arrangements: &[arr("table", "Table", 4, 6)],
    },
    BlockKind {
        id: "senses",
        name: "Senses & defenses",
        group: BlockGroup::CombatAndFeatures,
        fit: BlockFit::Flow,
        repeat: false,
        core: false,
        frame: Frame::Open,
        title: Some("Senses & defenses"),
        arrangements: &[arr("list", "List", 4, 4)],
    },
    BlockKind {
        id: "proficiencies",
        name: "Proficiencies & languages",
        group: BlockGroup::CombatAndFeatures,
        fit: BlockFit::Flow,
        repeat: false,
        core: false,
        frame: Frame::Open,
        title: Some("Training & proficiencies"),
        arrangements: &[arr("list", "List", 4, 7)],
    },
    BlockKind {
        id: "conditions",
        name: "Conditions & exhaustion",
        group: BlockGroup::CombatAndFeatures,
        fit: BlockFit::Whole,
        repeat: false,
        core: false,
        frame: Frame::Open,
        title: Some("Conditions"),
        arrangements: &[arr("grid", "Grid", 6, 7), arr("column", "Column", 3, 19)],
    },
    BlockKind {
        id: "slots",
        name: "Spellcasting & slots",
        group: BlockGroup::Spells,
        fit: BlockFit::Whole,
        repeat: true,
        core: true,
        frame: Frame::Open,
        title: Some("Spellcasting"),
        arrangements: &[
            arr("row", "Row of 9 levels", 6, 13),
            arr("grid", "Grid 3 x 3", 6, 16),
            arr("compact", "Compact strips", 6, 8),
            arr("classic", "Classic: casting header", 12, 4),
        ],
    },
    BlockKind {
        id: "spells",
        name: "Spell list",
        group: BlockGroup::Spells,
        fit: BlockFit::Flow,
        repeat: true,
        core: true,
        frame: Frame::Open,
        title: Some("Spells"),
        arrangements: &[
            arr("full", "Full table", 8, 13),
            arr("by-level", "By level, names", 3, 6),
            arr("basic", "Basic fixed rows", 12, 30),
            arr("classic", "Classic: by level, 3 columns", 12, 20),
        ],
    },
    BlockKind {
        id: "equipment",
        name: "Equipment",
        group: BlockGroup::Gear,
        fit: BlockFit::Flow,
        repeat: true,
        core: true,
        frame: Frame::Open,
        title: Some("Equipment"),
        arrangements: &[
            arr("table", "Table", 5, 6),
            arr("list", "Two-column list", 6, 5),
            arr("classic", "Classic: coins + list", 3, 14),
        ],
    },
    BlockKind {
        id: "attunement",
        name: "Attunement",
        group: BlockGroup::Gear,
        fit: BlockFit::Whole,
        repeat: false,
        core: false,
        frame: Frame::Line,
        title: Some("Attunement"),
        arrangements: &[arr("column", "Column", 4, 6), arr("row", "Row", 6, 3)],
    },
    BlockKind {
        id: "coins",
        name: "Coins & carrying",
        group: BlockGroup::Gear,
        fit: BlockFit::Whole,
        repeat: false,
        core: false,
        frame: Frame::Line,
        title: Some("Coins & carrying"),
        arrangements: &[
            arr("row", "Row", 6, 9),
            arr("column", "Column", 2, 13),
            arr("strip", "One strip", 6, 4),
        ],
    },
    BlockKind {
        id: "portrait",
        name: "Portrait",
        group: BlockGroup::Story,
        fit: BlockFit::Whole,
        repeat: false,
        core: false,
        frame: Frame::Line,
        title: None,
        arrangements: &[arr("framed", "Framed", 3, 8)],
    },
    BlockKind {
        id: "appearance",
        name: "Appearance",
        group: BlockGroup::Story,
        fit: BlockFit::Flow,
        repeat: false,
        core: false,
        frame: Frame::Open,
        title: Some("Appearance"),
        arrangements: &[arr("fields", "Fields", 4, 11)],
    },
    BlockKind {
        id: "personality",
        name: "Personality",
        group: BlockGroup::Story,
        fit: BlockFit::Flow,
        repeat: true,
        core: false,
        frame: Frame::Open,
        title: Some("Personality"),
        arrangements: &[
            arr("grid", "2 x 2 grid", 6, 8),
            arr("column", "Column", 3, 14),
            arr("classic", "Classic: captioned boxes", 4, 14),
        ],
    },
    BlockKind {
        id: "story",
        name: "Story text",
        group: BlockGroup::Story,
        fit: BlockFit::Flow,
        repeat: true,
        core: false,
        frame: Frame::Open,
        title: Some("Backstory"),
        arrangements: &[arr("text", "Text", 3, 6)],
    },
    BlockKind {
        id: "notes",
        name: "Notes",
        group: BlockGroup::Story,
        fit: BlockFit::Fill,
        repeat: true,
        core: false,
        frame: Frame::Open,
        title: Some("Notes"),
        arrangements: &[arr("lines", "Lines", 2, 3)],
    },
    BlockKind {
        id: "companion",
        name: "Companion",
        group: BlockGroup::Story,
        fit: BlockFit::Flow,
        repeat: true,
        core: false,
        frame: Frame::Card,
        title: Some("Companion"),
        arrangements: &[arr("stat-block", "Stat block", 6, 16)],
    },
];

/// The catalogue entry for a stored kind id; `None` for a kind this version does not know
/// (kept in the file, shown as "Unknown block" and left blank when printing, §8).
#[must_use]
pub fn block_kind(id: &str) -> Option<&'static BlockKind> {
    CATALOGUE.iter().find(|k| k.id == id)
}
