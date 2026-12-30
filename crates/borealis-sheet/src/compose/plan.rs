//! The plan of a composition: which designed pages print (roles, page selection, print rules),
//! every placed block with its rectangle and text sizes, reading order (spec §7 rule 1, §15) and
//! chains (rule 2).

use super::content;
use super::Env;
use crate::sheet_layout::{
    Block, BlockFit, BlockKind, GridGeometry, LayoutPage, PageRole, PrintRule, RectPt, WhenEmpty,
    TEXT_FLOOR_PT,
};
use crate::PageSelection;
use serde_json::{Map, Value};

/// Body size every drawer is designed at (`k = 1`); a block's text size `s` draws at `k = s / BODY`.
pub(crate) const BODY_PT: f32 = 7.4;
/// Option keys that filter a block's content: blocks chain only when these match (rule 2).
const FILTER_KEYS: &[&str] = &["groups", "source", "sources", "caster"];

/// A block's heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Title {
    /// The kind's default (edition-aware, chosen by the drawer).
    Default,
    /// No heading.
    Hidden,
    /// The user's heading.
    Text(String),
}

/// One placed block, resolved.
#[derive(Debug, Clone)]
pub(crate) struct BlockSpec {
    /// Index of the designed page in [`Plan::pages`].
    pub page: usize,
    pub id: String,
    pub kind_id: String,
    pub kind: Option<&'static BlockKind>,
    /// Effective arrangement id (empty for an unknown kind).
    pub arrangement: String,
    pub rect: RectPt,
    /// Grid cells `(x, y, w, h)` of `rect` (flexible edges move `y` and `h`).
    pub cells: (u32, u32, u32, u32),
    pub base: f32,
    pub min: f32,
    pub shrink: bool,
    pub title: Title,
    /// The frame the layout set explicitly (`None`: the kind's own look).
    pub frame: Option<String>,
    pub when_empty: WhenEmpty,
    pub options: Map<String, Value>,
    /// Index into [`Plan::chains`] for flow blocks.
    pub chain: Option<usize>,
    /// Shows what fits and points at the next full block of its kind for the rest.
    pub preview: bool,
    /// The page has a portrait block of its own (appearance then shows only its fields).
    pub page_portrait: bool,
}

impl BlockSpec {
    /// A string option.
    pub fn opt_str(&self, key: &str) -> Option<&str> {
        self.options.get(key).and_then(Value::as_str)
    }

    /// A boolean option.
    pub fn opt_bool(&self, key: &str) -> Option<bool> {
        self.options.get(key).and_then(Value::as_bool)
    }

    /// The kind's overflow behaviour (`Whole` for unknown kinds, which print blank).
    pub fn fit(&self) -> BlockFit {
        self.kind.map_or(BlockFit::Whole, |k| k.fit)
    }

    /// The name the palette uses for this block's kind.
    pub fn kind_name(&self) -> &'static str {
        self.kind.map_or("Unknown block", |k| k.name)
    }
}

/// One designed page that prints.
#[derive(Debug, Clone)]
pub(crate) struct PagePlan {
    pub id: String,
    /// Blocks in reading order.
    pub blocks: Vec<BlockSpec>,
}

/// Blocks of one chain, in reading order: `(page, block)` indices.
#[derive(Debug, Clone)]
pub(crate) struct ChainPlan {
    pub members: Vec<(usize, usize)>,
}

/// The resolved layout.
#[derive(Debug, Clone)]
pub(crate) struct Plan {
    pub pages: Vec<PagePlan>,
    pub chains: Vec<ChainPlan>,
}

/// Whether the page selection keeps a page of `role` (spec §14: the old page selection filters
/// designed pages by role; their continuation pages follow).
pub(crate) fn role_selected(role: PageRole, sel: PageSelection, y2024: bool) -> bool {
    match role {
        PageRole::Core => sel.core,
        PageRole::Features => sel.core || if y2024 { sel.inventory } else { sel.story },
        PageRole::Spells => sel.spellcasting,
        PageRole::Inventory => sel.inventory,
        PageRole::Story => sel.story,
        PageRole::Other => true,
    }
}

fn cells(n: i64) -> u32 {
    u32::try_from(n.max(0)).unwrap_or(0)
}

/// Reading order of a page: its explicit order first, then the rest by top edge, then start edge.
pub(crate) fn reading_order(page: &LayoutPage) -> Vec<&Block> {
    let mut auto: Vec<&Block> = page.blocks.iter().collect();
    auto.sort_by_key(|b| (b.y, b.x));
    let Some(order) = &page.order else {
        return auto;
    };
    let mut out: Vec<&Block> = order
        .iter()
        .filter_map(|id| page.blocks.iter().find(|b| &b.id == id))
        .collect();
    out.dedup_by(|a, b| a.id == b.id);
    for b in auto {
        if !out.iter().any(|o| o.id == b.id) {
            out.push(b);
        }
    }
    out
}

/// The arrangement a block prints in: its own, except that the legacy spellcasting setting prints
/// spell lists in the full table as the basic fixed rows (today's legacy spell page).
fn arrangement_for(env: &Env, b: &Block) -> String {
    let arr = b.effective_arrangement().unwrap_or_default();
    if env.o.legacy_spellcasting && b.kind == "spells" && arr == "full" {
        return "basic".to_string();
    }
    arr.to_string()
}

fn spec_for(env: &Env, page: usize, b: &Block, geo: &GridGeometry) -> BlockSpec {
    let layout = env.layout;
    let kind = b.catalogue_kind();
    let fit = b.fit.as_ref();
    let base = fit
        .and_then(|f| f.base)
        .unwrap_or(layout.text.base)
        .max(TEXT_FLOOR_PT);
    let min = fit
        .and_then(|f| f.min)
        .unwrap_or(layout.text.min)
        .clamp(TEXT_FLOOR_PT, base);
    let shrink = fit.and_then(|f| f.shrink).unwrap_or(true) && min < base;
    let title = match &b.title {
        None => Title::Default,
        Some(None) => Title::Hidden,
        Some(Some(t)) => Title::Text(t.clone()),
    };
    BlockSpec {
        page,
        id: b.id.clone(),
        kind_id: b.kind.clone(),
        kind,
        arrangement: arrangement_for(env, b),
        rect: geo.cell_rect(cells(b.x), cells(b.y), cells(b.w), cells(b.h)),
        cells: (cells(b.x), cells(b.y), cells(b.w), cells(b.h)),
        base,
        min,
        shrink,
        title,
        frame: b.frame.clone(),
        when_empty: b.when_empty.unwrap_or(WhenEmpty::Frame),
        options: b.options.clone(),
        chain: None,
        preview: false,
        page_portrait: false,
    }
}

/// Block option: what prints in the block's place when its kind has nothing for this character
/// (`{"kind": "notes", "arrangement": .., "title": "Notes" | null}`). The Compact layout prints
/// conditions and notes where a non-caster's spell blocks would be blank.
pub(crate) const EMPTY_AS: &str = "emptyAs";

/// `spec`, or the block its `emptyAs` option names when `spec` has no content for this character.
/// The stand-in keeps the rectangle, text sizes and frame; it takes its own default options.
fn stand_in(env: &Env, spec: BlockSpec) -> BlockSpec {
    let Some(Value::Object(alt)) = spec.options.get(EMPTY_AS) else {
        return spec;
    };
    let Some(kind) = alt
        .get("kind")
        .and_then(Value::as_str)
        .and_then(crate::sheet_layout::block_kind)
    else {
        return spec;
    };
    if kind.id == spec.kind_id || content::has_content(env, &spec) {
        return spec;
    }
    let arrangement = alt
        .get("arrangement")
        .and_then(Value::as_str)
        .and_then(|a| kind.arrangement(a))
        .unwrap_or_else(|| kind.default_arrangement());
    let title = match alt.get("title") {
        Some(Value::Null) => Title::Hidden,
        Some(Value::String(t)) => Title::Text(t.clone()),
        _ => Title::Default,
    };
    // The stand-in takes its own default options; the block's flexible edges stay.
    let options: Map<String, Value> = spec
        .options
        .iter()
        .filter(|(k, _)| k.as_str() == super::flex::FLEX)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    BlockSpec {
        kind_id: kind.id.to_string(),
        kind: Some(kind),
        arrangement: arrangement.id.to_string(),
        title,
        options,
        ..spec
    }
}

/// The chain a block belongs to. A kind that does not repeat shows a fixed set of values, so each
/// of its blocks is a chain of its own (a second skills block shows the skills again).
fn chain_key(s: &BlockSpec) -> String {
    let key = content_key(s);
    if s.kind.is_some_and(|k| !k.repeat) {
        return format!("{key}|{}|{}", s.page, s.id);
    }
    key
}

fn content_key(s: &BlockSpec) -> String {
    let filter: Vec<String> = FILTER_KEYS
        .iter()
        .filter_map(|k| s.options.get(*k).map(|v| (k, v)))
        .filter(|(k, v)| !(**k == "groups" && v.as_str() == Some("all")))
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    format!("{}|{}|{}", s.kind_id, s.arrangement, filter.join(","))
}

fn filter_key(s: &BlockSpec) -> String {
    let key = content_key(s);
    let mut parts = key.splitn(3, '|');
    let kind = parts.next().unwrap_or_default();
    let _arrangement = parts.next();
    format!("{kind}|{}", parts.next().unwrap_or_default())
}

/// Resolve the layout for this character and page selection.
pub(crate) fn plan(env: &Env) -> Plan {
    let geo = GridGeometry::for_paper(env.o.lopts.paper);
    let y2024 = env.d.edition == crate::model_types::Edition::Dnd2024;
    let mut pages = Vec::new();
    for page in &env.layout.pages {
        if !role_selected(page.role, env.o.pages, y2024) {
            continue;
        }
        let idx = pages.len();
        let mut blocks: Vec<BlockSpec> = reading_order(page)
            .into_iter()
            .map(|b| stand_in(env, spec_for(env, idx, b, &geo)))
            .collect();
        let portrait = blocks.iter().any(|b| b.kind_id == "portrait");
        for b in &mut blocks {
            b.page_portrait = portrait;
        }
        if page.print == PrintRule::HasContent
            && !blocks.iter().any(|b| content::has_content(env, b))
        {
            continue;
        }
        pages.push(PagePlan {
            id: page.id.clone(),
            blocks,
        });
    }
    for (i, p) in pages.iter_mut().enumerate() {
        for b in &mut p.blocks {
            b.page = i;
        }
    }
    let chains = assign_chains(&mut pages);
    Plan { pages, chains }
}

/// Chains of flow blocks (same kind, arrangement and filter) in reading order; previews point at a
/// later full block of their kind and filter instead of chaining.
fn assign_chains(pages: &mut [PagePlan]) -> Vec<ChainPlan> {
    let order: Vec<(usize, usize)> = pages
        .iter()
        .enumerate()
        .flat_map(|(p, page)| (0..page.blocks.len()).map(move |b| (p, b)))
        .collect();
    let mut chains: Vec<ChainPlan> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for (n, &(p, b)) in order.iter().enumerate() {
        let spec = &pages[p].blocks[b];
        if spec.fit() != BlockFit::Flow {
            continue;
        }
        let wants_preview = spec.opt_bool("preview") == Some(true);
        let fkey = filter_key(spec);
        let has_full_later = order[n + 1..].iter().any(|&(lp, lb)| {
            let later = &pages[lp].blocks[lb];
            later.fit() == BlockFit::Flow
                && later.opt_bool("preview") != Some(true)
                && filter_key(later) == fkey
        });
        if wants_preview && has_full_later {
            pages[p].blocks[b].preview = true;
            continue;
        }
        let key = chain_key(spec);
        let idx = match keys.iter().position(|k| *k == key) {
            Some(i) => i,
            None => {
                keys.push(key);
                chains.push(ChainPlan {
                    members: Vec::new(),
                });
                chains.len() - 1
            }
        };
        chains[idx].members.push((p, b));
        pages[p].blocks[b].chain = Some(idx);
    }
    chains
}

/// The first `(page, block)` after `(page, block)` that shows the full content of a preview block.
pub(crate) fn preview_target(plan: &Plan, at: (usize, usize)) -> Option<(usize, usize)> {
    let spec = &plan.pages[at.0].blocks[at.1];
    let fkey = filter_key(spec);
    plan.pages
        .iter()
        .enumerate()
        .flat_map(|(p, page)| (0..page.blocks.len()).map(move |b| (p, b)))
        .filter(|&(p, b)| (p, b) > at)
        .find(|&(p, b)| {
            let s = &plan.pages[p].blocks[b];
            s.chain.is_some() && filter_key(s) == fkey
        })
}
