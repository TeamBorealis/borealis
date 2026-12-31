//! Inventory, equipment, attunement and currency services.

use crate::builder::apply;
use crate::dto::{CharacterSnapshot, ElementSummary, Page};
use crate::dto_ext::{EquipRequest, ItemFilter, ItemPatch, ItemSummary};
use crate::elements::summary;
use crate::error::{ApiError, ApiResult};
use crate::gear_info::{category, cost_cp, is_item, rarity, requires_attunement, weight_lb};
use crate::item_categories::{keywords, list_category, matches_item_search, proxy_rows};
use crate::session::Draft;
use crate::state::AppState;
use borealis_engine::commands;
use borealis_engine::money::Coin;
use borealis_engine::proxy::ProxyEntry;
use borealis_engine::state::{CharacterState, Coins, EquipSlot, InventoryItem};

const DEFAULT_PAGE: usize = 100;
const MAX_PAGE: usize = 1000;
const MAX_QUANTITY: u32 = 9999;
const MAX_COIN_DELTA: i64 = 1_000_000_000;
/// Largest typed count of one coin (GitHub #82); the same bound as one adjustment.
const MAX_COIN_COUNT: i64 = MAX_COIN_DELTA;
const MAX_TEXT_CHARS: usize = 2000;

/// Parse a contract coin key.
///
/// # Errors
/// `invalid_argument` for anything but `cp sp ep gp pp`.
pub fn coin_of(key: &str) -> ApiResult<Coin> {
    match key {
        "cp" => Ok(Coin::Cp),
        "sp" => Ok(Coin::Sp),
        "ep" => Ok(Coin::Ep),
        "gp" => Ok(Coin::Gp),
        "pp" => Ok(Coin::Pp),
        _ => Err(ApiError::invalid("Unknown coin.")),
    }
}

/// Re-express all money with `to` as the highest denomination used (electrum only when asked for).
#[must_use]
pub fn convert_coins(coins: &Coins, to: Coin) -> Coins {
    let mut rest = coins.total_cp();
    let mut out = Coins::default();
    for coin in Coin::ALL.iter().rev().filter(|c| c.rate() <= to.rate()) {
        if *coin == Coin::Ep && to != Coin::Ep {
            continue;
        }
        let n = rest / coin.rate();
        rest -= n * coin.rate();
        out = out.deposit(*coin, n);
    }
    out
}

fn line_index(state: &CharacterState, uid: &str) -> ApiResult<usize> {
    state
        .inventory
        .items
        .iter()
        .position(|i| i.uid == uid)
        .ok_or_else(|| ApiError::not_found("That item is not in the inventory."))
}

fn check_text(text: &str, what: &str) -> ApiResult<()> {
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(ApiError::invalid(format!(
            "{what} is longer than {MAX_TEXT_CHARS} characters."
        )));
    }
    Ok(())
}

fn requested_slot(
    el: Option<&borealis_content::Element>,
    request: EquipRequest,
) -> Option<EquipSlot> {
    match request {
        EquipRequest::Auto => None,
        EquipRequest::Primary | EquipRequest::TwoHanded | EquipRequest::Versatile => {
            Some(EquipSlot::PrimaryHand)
        }
        EquipRequest::Secondary => Some(EquipSlot::SecondaryHand),
        EquipRequest::Worn => Some(match el {
            Some(e)
                if e.ty == "Armor"
                    && e.setter_value("armor").map(str::to_lowercase) == Some("shield".into()) =>
            {
                EquipSlot::SecondaryHand
            }
            Some(e) if e.ty == "Armor" => EquipSlot::Armor,
            _ => EquipSlot::Worn,
        }),
    }
}

impl AppState {
    /// Search the item catalogue (name ranking: prefix before substring), paged. A category
    /// matches the way the equipment screen lists it ([`list_category`]).
    ///
    /// # Errors
    /// `not_found` when `character_id` is given but not open.
    pub fn search_items(&self, filter: &ItemFilter) -> ApiResult<Page<ItemSummary>> {
        let scope = self.item_scope(filter.character_id.as_deref())?;
        let hub = self.hub()?;
        let query = filter.query.as_deref().unwrap_or("").trim();
        let needle = Some(query.to_lowercase()).filter(|q| !q.is_empty());
        let category = filter.category.as_deref();
        let source_ok = |s: &str| filter.source.as_deref().is_none_or(|f| f == s);
        // Inside a category: Aurora's filter (every word in the name or a keyword), by name.
        // Without one: a name search ranked prefix-first, over the content items only (IM13 D4).
        let rank = |name: &str, keywords: &dyn Fn() -> Vec<String>| match (category, &needle) {
            (_, None) => Some(0),
            (Some(_), Some(_)) => matches_item_search(name, &keywords(), query).then_some(0),
            (None, Some(n)) => name_rank(name, n),
        };
        let mut hits: Vec<(u8, Hit<'_>)> = hub
            .store
            .iter()
            .map(|s| s.element.as_ref())
            .filter(|e| is_item(e) && scope.admits(e) && source_ok(&e.source))
            .filter(|e| category.is_none_or(|c| list_category(e) == c))
            .filter_map(|e| rank(&e.name, &|| keywords(e)).map(|r| (r, Hit::Item(e))))
            .collect();
        if let Some(c) = category {
            let uni = hub.engine.universe(scope.universe_ruleset());
            hits.extend(
                proxy_rows(uni, &scope, c)
                    .into_iter()
                    .filter(|p| source_ok(p.source))
                    .filter_map(|p| rank(&p.name, &|| p.keywords()).map(|r| (r, Hit::Proxy(p)))),
            );
        }
        hits.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.name().cmp(b.1.name()))
                .then_with(|| a.1.id().cmp(b.1.id()))
        });
        let total = hits.len();
        let take = filter.limit.unwrap_or(DEFAULT_PAGE).min(MAX_PAGE);
        let items = hits
            .into_iter()
            .skip(filter.offset.unwrap_or(0))
            .take(take)
            .map(|(_, h)| match h {
                Hit::Item(e) => item_row(&hub.store, e),
                Hit::Proxy(p) => proxy_row(&p),
            })
            .collect();
        Ok(Page { total, items })
    }

    /// Add an item, optionally paying for it (make-change applies). `base_item_id` layers a magic
    /// item on a base item.
    ///
    /// # Errors
    /// `invalid_argument` for a bad quantity, `requirement_failed` for unknown items or too little money.
    pub fn add_item(
        &self,
        id: &str,
        item_id: &str,
        quantity: u32,
        buy: bool,
        base_item_id: Option<&str>,
    ) -> ApiResult<CharacterSnapshot> {
        if !(1..=MAX_QUANTITY).contains(&quantity) {
            return Err(ApiError::invalid("Quantity must be between 1 and 9999."));
        }
        self.mutate(id, |ctx, d| {
            let engine = &ctx.hub.engine;
            let store = &ctx.hub.store;
            // Aurora's proxy items are not in the store; the universe resolves them (B-06).
            let in_store = store.element(item_id);
            let el = in_store
                .or_else(|| {
                    engine
                        .universe(d.character.build.ruleset)
                        .get(item_id)
                        .map(|u| u.el.as_ref())
                })
                .filter(|e| is_item(e))
                .ok_or_else(|| ApiError::not_found("That item does not exist."))?;
            let stackable = in_store.is_some();
            // Aurora adds a generic magic weapon or armor only on a base chosen in its second list.
            crate::base_items::check_base(
                engine.universe(d.character.build.ruleset),
                item_id,
                base_item_id,
            )?;
            let (base, adorner) = match base_item_id {
                Some(b) => (b, Some(item_id)),
                None => (item_id, None),
            };
            if buy {
                let total = cost_cp(el).saturating_mul(u64::from(quantity));
                let state = commands::withdraw(&d.character.build, Coin::Cp, total)
                    .map_err(|_| ApiError::requirement("Not enough money to buy that."))?;
                d.character.build = state.state;
            }
            // A proxy never stacks: each add is a line of its own, as in Aurora.
            if adorner.is_none()
                && stackable
                && stack_onto_existing(&mut d.character.build, base, quantity)
            {
                return Ok(());
            }
            let out = match adorner {
                Some(a) => {
                    commands::add_adorned_item(engine, &d.character.build, base, a, quantity)?
                }
                None => commands::add_item(engine, &d.character.build, base, quantity)?,
            };
            apply(d, out);
            Ok(())
        })
    }

    /// Remove one piece of a stack, or the whole line.
    ///
    /// # Errors
    /// `not_found` for an unknown line.
    pub fn remove_item(&self, id: &str, uid: &str, all: bool) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let i = line_index(&d.character.build, uid)?;
            if !all && d.character.build.inventory.items[i].amount > 1 {
                d.character.build.inventory.items[i].amount -= 1;
                return Ok(());
            }
            let out = commands::remove_item(&ctx.hub.engine, &d.character.build, uid)?;
            apply(d, out);
            Ok(())
        })
    }

    /// Equip an item; attunement is taken when the limit allows, else a warning is returned.
    ///
    /// # Errors
    /// `not_found`, or `requirement_failed` for items that cannot be equipped.
    pub fn equip_item(
        &self,
        id: &str,
        uid: &str,
        request: EquipRequest,
    ) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let i = line_index(&d.character.build, uid)?;
            // GitHub #101: a magic weapon or armor naming one base is held or worn as that base
            let el = borealis_engine::item_base::used_as(
                ctx.hub.engine.universe(d.character.build.ruleset),
                &d.character.build.inventory.items[i],
            )
            .map(|b| b.el.as_ref());
            if request == EquipRequest::Versatile
                && !el.is_some_and(|e| {
                    e.setter_value("versatile")
                        .is_some_and(|v| !v.trim().is_empty())
                })
            {
                return Err(ApiError::requirement("That weapon is not versatile."));
            }
            let slot = requested_slot(el, request);
            let out = commands::equip(&ctx.hub.engine, &d.character.build, uid, slot)?;
            apply(d, out);
            if request == EquipRequest::Versatile {
                hold_with_both_hands(d, uid);
            }
            Ok(())
        })
    }

    /// Unequip an item (ends attunement).
    ///
    /// # Errors
    /// `not_found` for an unknown line.
    pub fn unequip_item(&self, id: &str, uid: &str) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let out = commands::unequip(&ctx.hub.engine, &d.character.build, uid)?;
            apply(d, out);
            Ok(())
        })
    }

    /// Switch "Override requirements" (U12, issue 3) on a line: its grants apply although the
    /// granted elements' own requirements fail. Saved with the character; off by default.
    ///
    /// # Errors
    /// `not_found` for an unknown line.
    pub fn set_item_requirements_override(
        &self,
        id: &str,
        uid: &str,
        on: bool,
    ) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let out =
                commands::set_requirements_override(&ctx.hub.engine, &d.character.build, uid, on)?;
            apply(d, out);
            Ok(())
        })
    }

    /// Keep a weapon's line in the attacks table while it is not held (Aurora's "Add to Attacks &
    /// Spellcasting", GitHub #28). A weapon already on the list stays there once.
    ///
    /// # Errors
    /// `not_found` for an unknown line; `requirement_failed` for an item that is not a weapon.
    pub fn add_to_attacks(&self, id: &str, uid: &str) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            line_index(&d.character.build, uid)?;
            let out = commands::list_attack(&ctx.hub.engine, &d.character.build, uid, true)?;
            apply(d, out);
            Ok(())
        })
    }

    /// Attune to or end attunement with an item (limit enforced).
    ///
    /// # Errors
    /// `requirement_failed` when the item is not equipped, needs no attunement or the limit is reached.
    pub fn set_attuned(&self, id: &str, uid: &str, attuned: bool) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let engine = &ctx.hub.engine;
            let out = if attuned {
                commands::attune(engine, &d.character.build, uid)?
            } else {
                commands::unattune(engine, &d.character.build, uid)?
            };
            apply(d, out);
            Ok(())
        })
    }

    /// Enter the maximum of a dice-valued charge resource of an item (rolled at the table).
    ///
    /// # Errors
    /// `invalid_argument` for an unknown line or resource, or a value the dice cannot give.
    pub fn set_rolled_max(
        &self,
        id: &str,
        uid: &str,
        resource: &str,
        value: u32,
    ) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let out = commands::set_rolled_max(
                &ctx.hub.engine,
                &d.character.build,
                uid,
                resource,
                value,
            )?;
            apply(d, out);
            Ok(())
        })
    }

    /// Roll the maximum of a dice-valued charge resource of an item again.
    ///
    /// # Errors
    /// `invalid_argument` for an unknown line or resource.
    pub fn reroll_max(&self, id: &str, uid: &str, resource: &str) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let out = commands::reroll_max(&ctx.hub.engine, &d.character.build, uid, resource)?;
            apply(d, out);
            Ok(())
        })
    }

    /// Move an item to storage 1 or 2, or back to being carried (0).
    ///
    /// GitHub #126: a container the save does not name yet (a new character names none) is
    /// created under the name the snapshot shows for it, so storing in 2 creates 1 as well.
    ///
    /// # Errors
    /// `invalid_argument` for another container, `not_found` for an unknown line.
    pub fn store_item(&self, id: &str, uid: &str, storage: u8) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |_, d| {
            let name = match storage {
                0 => None,
                1 | 2 => {
                    let slot = usize::from(storage);
                    let storages = &mut d.character.build.inventory.storages;
                    // an item's container is its name's position in `storages`: 2 needs a 1
                    while storages.len() < slot {
                        let next = storage_name(storages, storages.len() + 1);
                        storages.push(next);
                    }
                    Some(storages[slot - 1].clone())
                }
                _ => return Err(ApiError::invalid("Choose carried, storage 1 or storage 2.")),
            };
            let out = commands::move_to_storage(&d.character.build, uid, name.as_deref())?;
            apply(d, out);
            Ok(())
        })
    }

    /// Move a line one place up or down.
    ///
    /// # Errors
    /// `not_found` for an unknown line, `invalid_argument` for a bad direction.
    pub fn move_item(&self, id: &str, uid: &str, direction: &str) -> ApiResult<CharacterSnapshot> {
        let step: isize = match direction {
            "up" => -1,
            "down" => 1,
            _ => return Err(ApiError::invalid("Direction must be up or down.")),
        };
        self.mutate(id, |_, d| {
            let items = &mut d.character.build.inventory.items;
            let i = items
                .iter()
                .position(|x| x.uid == uid)
                .ok_or_else(|| ApiError::not_found("That item is not in the inventory."))?;
            // B3: added picks' lines are not listed, so a move steps over them
            let mut j = i.checked_add_signed(step);
            while let Some(k) = j.filter(|k| *k < items.len() && items[*k].added_pick) {
                j = k.checked_add_signed(step);
            }
            if let Some(j) = j.filter(|j| *j < items.len()) {
                items.swap(i, j);
            }
            Ok(())
        })
    }

    /// Put the inventory lines in the order of `uids` (GitHub #143: sorting the inventory). `uids`
    /// names every listed line once; added picks' lines are not listed and keep their places (B3).
    ///
    /// # Errors
    /// `invalid_argument` when `uids` is not exactly the listed lines.
    pub fn reorder_items(&self, id: &str, uids: &[String]) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |_, d| {
            let items = &mut d.character.build.inventory.items;
            let mut listed: Vec<Option<InventoryItem>> = items
                .iter()
                .filter(|i| !i.added_pick)
                .cloned()
                .map(Some)
                .collect();
            let mut ordered = Vec::with_capacity(listed.len());
            for uid in uids {
                let line = listed
                    .iter_mut()
                    .find(|l| l.as_ref().is_some_and(|i| &i.uid == uid))
                    .and_then(Option::take)
                    .ok_or_else(not_the_inventory)?;
                ordered.push(line);
            }
            if listed.iter().any(Option::is_some) {
                return Err(not_the_inventory());
            }
            let mut ordered = ordered.into_iter();
            for slot in items.iter_mut().filter(|i| !i.added_pick) {
                if let Some(line) = ordered.next() {
                    *slot = line;
                }
            }
            Ok(())
        })
    }

    /// Edit the display name, notes and visibility of a line.
    ///
    /// # Errors
    /// `not_found` for an unknown line, `invalid_argument` for overlong text.
    pub fn update_item_details(
        &self,
        id: &str,
        uid: &str,
        patch: &ItemPatch,
    ) -> ApiResult<CharacterSnapshot> {
        if let Some(n) = &patch.display_name {
            check_text(n, "The name")?;
        }
        if let Some(n) = &patch.notes {
            check_text(n, "The notes")?;
        }
        self.mutate(id, |_, d| {
            let i = line_index(&d.character.build, uid)?;
            let item = &mut d.character.build.inventory.items[i];
            if let Some(n) = &patch.display_name {
                let n = n.trim();
                item.alt_name = (!n.is_empty()).then(|| n.to_string());
            }
            if let Some(n) = &patch.notes {
                item.notes = (!n.trim().is_empty()).then(|| n.clone());
            }
            if let Some(show) = patch.list_in_inventory {
                item.hidden = !show;
            }
            if let Some(card) = patch.show_card {
                item.card = card;
            }
            Ok(())
        })
    }

    /// Open an equipment pack into its contents.
    ///
    /// # Errors
    /// `invalid_argument` when the line is not a pack.
    pub fn extract_pack(&self, id: &str, uid: &str) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let engine = &ctx.hub.engine;
            let i = line_index(&d.character.build, uid)?;
            let line = d.character.build.inventory.items[i].clone();
            let contents = ctx
                .hub
                .store
                .element(&line.item)
                .and_then(|e| e.extract.as_ref())
                .filter(|x| !x.items.is_empty())
                .ok_or_else(|| ApiError::invalid("That item is not an equipment pack."))?;
            let out = commands::remove_item(engine, &d.character.build, uid)?;
            apply(d, out);
            for _ in 0..line.amount {
                for part in &contents.items {
                    let amount = part.amount.unwrap_or(1);
                    if !stack_onto_existing(&mut d.character.build, &part.id, amount) {
                        let out = commands::add_item(engine, &d.character.build, &part.id, amount)?;
                        apply(d, out);
                    }
                }
            }
            Ok(())
        })
    }

    /// Add (`delta` > 0) or remove (`delta` < 0, with make-change) coins.
    ///
    /// # Errors
    /// `invalid_argument` for an unknown coin or absurd amount, `requirement_failed` when the
    /// total value is insufficient.
    pub fn adjust_coins(&self, id: &str, coin: &str, delta: i64) -> ApiResult<CharacterSnapshot> {
        let coin = coin_of(coin)?;
        if delta.abs() > MAX_COIN_DELTA {
            return Err(ApiError::invalid("That amount of coins is too large."));
        }
        let n = delta.unsigned_abs();
        self.mutate(id, |_, d| {
            if delta >= 0 {
                d.character.build = commands::deposit(&d.character.build, coin, n);
                return Ok(());
            }
            let out = commands::withdraw(&d.character.build, coin, n)
                .map_err(|_| ApiError::requirement("Not enough coins."))?;
            apply(d, out);
            Ok(())
        })
    }

    /// Set the count of one coin to a typed amount (GitHub #82); the other coins are unchanged.
    ///
    /// # Errors
    /// `invalid_argument` for an unknown coin, a negative amount or one above a billion.
    pub fn set_coins(&self, id: &str, coin: &str, amount: i64) -> ApiResult<CharacterSnapshot> {
        let coin = coin_of(coin)?;
        if !(0..=MAX_COIN_COUNT).contains(&amount) {
            return Err(ApiError::invalid(
                "A coin amount must be a whole number from 0 to 1,000,000,000.",
            ));
        }
        let n = amount.unsigned_abs();
        self.mutate(id, |_, d| {
            d.character.build = commands::set_coins(&d.character.build, coin, n);
            Ok(())
        })
    }

    /// Re-express all coins with `to` as the highest denomination.
    ///
    /// # Errors
    /// `invalid_argument` for an unknown coin.
    pub fn convert_coins(&self, id: &str, to: &str) -> ApiResult<CharacterSnapshot> {
        let to = coin_of(to)?;
        self.mutate(id, |_, d| {
            let inv = &mut d.character.build.inventory;
            inv.coins = convert_coins(&inv.coins, to);
            Ok(())
        })
    }

    /// Rename the two storage containers; stored items follow their container.
    ///
    /// GitHub #126: a save can name more than two (an Aurora file can). Those keep their names
    /// and their items, and a new name may not take one of theirs, since stored items point at
    /// their container by name.
    ///
    /// # Errors
    /// `invalid_argument` for empty, overlong or identical names, or a name another container has.
    pub fn set_storage_names(&self, id: &str, names: [String; 2]) -> ApiResult<CharacterSnapshot> {
        let names = names.map(|n| n.trim().to_string());
        if names.iter().any(|n| n.is_empty() || n.chars().count() > 60) {
            return Err(ApiError::invalid(
                "Storage names must be 1 to 60 characters.",
            ));
        }
        if names[0].eq_ignore_ascii_case(&names[1]) {
            return Err(ApiError::invalid("The two storages need different names."));
        }
        self.mutate(id, |_, d| {
            let inv = &mut d.character.build.inventory;
            let old = inv.storages.clone();
            let others = old.get(2..).unwrap_or_default();
            if others
                .iter()
                .any(|o| names.iter().any(|n| n.eq_ignore_ascii_case(o)))
            {
                return Err(ApiError::invalid("Another storage already has that name."));
            }
            for item in &mut inv.items {
                let slot = item
                    .storage
                    .as_ref()
                    .and_then(|s| old.iter().position(|o| o == s));
                item.storage = slot.and_then(|p| names.get(p).or(old.get(p)).cloned());
            }
            inv.storages = names.iter().chain(others).cloned().collect();
            Ok(())
        })
    }
}

/// The refusal of an order that is not the listed inventory lines, each once.
fn not_the_inventory() -> ApiError {
    ApiError::invalid("The inventory has changed. Sort it again.")
}

/// The name of storage container `slot` (1 or 2): the saved one, or else "Storage 1" or
/// "Storage 2", numbered ("Storage 2 (2)") when another container already has that name, since
/// stored items point at their container by name.
#[must_use]
pub fn storage_name(storages: &[String], slot: usize) -> String {
    if let Some(saved) = storages.get(slot - 1) {
        return saved.clone();
    }
    let default = format!("Storage {slot}");
    let taken = |n: &str| storages.iter().any(|s| s.eq_ignore_ascii_case(n));
    std::iter::once(default.clone())
        .chain((2..).map(|i| format!("{default} ({i})")))
        .find(|n| !taken(n))
        .unwrap_or(default)
}

/// Rank a name against a lowercase needle: 0 exact, 1 prefix, 2 word prefix, 3 substring.
fn name_rank(name: &str, needle: &str) -> Option<u8> {
    let n = name.to_lowercase();
    if n == needle {
        Some(0)
    } else if n.starts_with(needle) {
        Some(1)
    } else if n.split_whitespace().any(|w| w.starts_with(needle)) {
        Some(2)
    } else if n.contains(needle) {
        Some(3)
    } else {
        None
    }
}

/// One row of an item search: a content item or one of Aurora's generated proxy items.
enum Hit<'a> {
    Item(&'a borealis_content::Element),
    Proxy(ProxyEntry<'a>),
}

impl Hit<'_> {
    fn name(&self) -> &str {
        match self {
            Self::Item(e) => &e.name,
            Self::Proxy(p) => &p.name,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Item(e) => &e.id,
            Self::Proxy(p) => &p.id,
        }
    }
}

/// Short text of a proxy row (the detail pane shows the target's description, P6).
const PROXY_ROW_TEXT: &str = "Equip it to gain what it grants.";

/// The row of a proxy item, without building it: no cost, weight or attunement.
fn proxy_row(p: &ProxyEntry<'_>) -> ItemSummary {
    use borealis_content::Ruleset;
    let rulesets = match p.ruleset {
        Some(Ruleset::Dnd2014) => vec![Ruleset::Dnd2014],
        Some(Ruleset::Dnd2024) => vec![Ruleset::Dnd2024],
        _ => vec![Ruleset::Dnd2014, Ruleset::Dnd2024],
    };
    ItemSummary {
        summary: ElementSummary {
            id: p.id.clone(),
            name: p.name.clone(),
            ty: "Item".into(),
            source: p.source.to_string(),
            source_name: p.source.to_string(),
            short_description: PROXY_ROW_TEXT.into(),
            prerequisites: None,
            rulesets,
            level: None,
            school: None,
            spell: None,
            armor: None,
            weapon: None,
            subclass_of: None,
        },
        category: p.category.clone(),
        cost_cp: 0,
        weight: 0.0,
        requires_attunement: false,
        rarity: None,
        bundled: false,
    }
}

pub(crate) fn item_row(
    store: &borealis_content::ContentStore,
    e: &borealis_content::Element,
) -> ItemSummary {
    let row: ElementSummary = summary(store, e);
    ItemSummary {
        summary: row,
        category: category(e),
        cost_cp: cost_cp(e),
        weight: weight_lb(e),
        requires_attunement: requires_attunement(e),
        rarity: rarity(e),
        bundled: store
            .get(&e.id)
            .is_some_and(|s| s.origin == borealis_content::PackOrigin::Core),
    }
}

/// Add to an identical plain stack instead of creating a line. Returns whether it stacked.
fn stack_onto_existing(state: &mut CharacterState, item: &str, quantity: u32) -> bool {
    let line = state.inventory.items.iter_mut().find(|i| {
        i.item == item
            && i.adorner.is_none()
            && i.equipped.is_none()
            && i.storage.is_none()
            && i.alt_name.is_none()
    });
    match line {
        Some(l) => {
            l.amount = l.amount.saturating_add(quantity).min(MAX_QUANTITY);
            true
        }
        None => false,
    }
}

/// Hold a versatile weapon in both hands: the off hand is freed.
fn hold_with_both_hands(d: &mut Draft, uid: &str) {
    for it in &mut d.character.build.inventory.items {
        if it.uid == uid {
            it.versatile = true;
        } else if it.equipped == Some(EquipSlot::SecondaryHand) {
            it.equipped = None;
            it.attuned = false;
        }
    }
}

#[cfg(test)]
#[path = "rolled_charges_tests.rs"]
mod rolled_charges_tests;
