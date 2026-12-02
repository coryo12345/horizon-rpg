//! Shops: what a trader sells (stock drawn from their profession's goods, refreshed daily) and
//! what they'll buy, at prices from item values and the kingdom's regional factors.
//!
//! A [`ShopView`] is the screen's content; the server rebuilds and resends it after every trade.
use super::{Goods, ITEMS, info, regional_factor};
use crate::rpg::npc::{Npc, Profession};
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;
use crate::rpg::world::plan::Kingdom;

/// Traders pay this share of an item's price when buying from players.
pub const BUYBACK: f64 = 0.4;
/// The most lines a shop lists.
pub const MAX_STOCK: usize = 10;

/// What a profession sells, and what it buys.
pub fn goods(p: Profession) -> (&'static [Goods], &'static [Goods]) {
    match p {
        Profession::Blacksmith => (&[Goods::Tool, Goods::Weapon, Goods::Armor, Goods::Metal], &[Goods::Ore, Goods::Metal, Goods::Gem, Goods::Weapon, Goods::Armor, Goods::Tool]),
        Profession::Innkeeper => (&[Goods::Food], &[Goods::Food, Goods::Crop]),
        Profession::Merchant => (&[Goods::Misc, Goods::Cloth, Goods::Lore, Goods::Magic, Goods::Gem, Goods::Tool], &[Goods::Gem, Goods::Cloth, Goods::Monster, Goods::Lore, Goods::Misc, Goods::Magic]),
        Profession::Stallkeeper => (&[Goods::Food, Goods::Crop, Goods::Cloth, Goods::Wood], &[Goods::Crop, Goods::Food, Goods::Wood, Goods::Stone, Goods::Cloth]),
        _ => (&[], &[]),
    }
}

/// How many of an item one purchase gives (cheap things come in bundles).
fn bundle(value: u32) -> u32 {
    match value {
        0..=1 => 16,
        2 => 8,
        3..=4 => 4,
        _ => 1,
    }
}

/// One line of a shop.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub item: String,
    pub count: u32,
    /// In copper, for `count`.
    pub price: u32,
}

impl Codec for Line {
    fn encode(&self, w: &mut Writer) {
        w.str(&self.item);
        w.varint(self.count as u64);
        w.varint(self.price as u64);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(Line { item: r.str()?, count: r.varint()? as u32, price: r.varint()? as u32 })
    }
}

/// A trader's prices for today.
#[derive(Clone, Debug, PartialEq)]
pub struct Shop {
    pub sells: Vec<Line>,
    buys: Vec<Goods>,
    kingdom_factor: Vec<(Goods, f64)>,
}

impl Shop {
    /// A trader's shop on `day`. Empty for those who don't trade.
    pub fn of(npc: &Npc, kingdom: &Kingdom, day: u64) -> Shop {
        let (sells, buys) = goods(npc.profession);
        let mut rng = Rng::new(combine(npc.seed ^ 0x5409, day));
        let mut pool: Vec<_> = ITEMS.iter().filter(|i| sells.contains(&i.kind)).collect();
        rng.shuffle(&mut pool);
        let n = rng.range_usize(6, MAX_STOCK).min(pool.len());
        let mut lines: Vec<Line> = pool[..n]
            .iter()
            .map(|i| {
                let count = bundle(i.value);
                let base = (i.value * count) as f64 * regional_factor(kingdom, i.kind);
                // Greedy traders mark up; kind ones go easy.
                let mood = if npc.has(crate::rpg::npc::Trait::Greedy) { 1.2 } else if npc.has(crate::rpg::npc::Trait::Kind) { 0.9 } else { 1.0 };
                Line { item: i.id.to_string(), count, price: ((base * mood).ceil() as u32).max(1) }
            })
            .collect();
        lines.sort_by_key(|l| l.price);
        let kingdom_factor = buys.iter().map(|g| (*g, regional_factor(kingdom, *g))).collect();
        Shop { sells: lines, buys: buys.to_vec(), kingdom_factor }
    }

    /// What the trader pays for one of `item`, or None if they don't want it.
    /// Prices for a customer the kingdom regards well or badly: what the trader sells costs
    /// `factor` times as much, and what they buy fetches as much less.
    pub fn reprice(&mut self, factor: f64) {
        let factor = factor.max(0.1);
        for l in &mut self.sells {
            l.price = ((l.price as f64 * factor).round() as u32).max(1);
        }
        for (_, f) in &mut self.kingdom_factor {
            *f /= factor;
        }
    }

    pub fn buy_price(&self, item: &str) -> Option<u32> {
        let i = info(item)?;
        let f = self.kingdom_factor.iter().find(|(g, _)| *g == i.kind)?.1;
        let p = (i.value as f64 * f * BUYBACK).floor() as u32;
        (p > 0 && self.buys.contains(&i.kind)).then_some(p)
    }

    /// Lines for the items a player carries that the trader would buy (item, held, price each).
    pub fn offers_for(&self, held: &[(String, u32)]) -> Vec<Line> {
        let mut out: Vec<Line> = Vec::new();
        for (item, n) in held {
            if *n == 0 {
                continue;
            }
            if let Some(price) = self.buy_price(item) {
                match out.iter_mut().find(|l| l.item == *item) {
                    Some(l) => l.count += n,
                    None => out.push(Line { item: item.clone(), count: *n, price }),
                }
            }
        }
        out.sort_by(|a, b| (b.price * b.count).cmp(&(a.price * a.count)));
        out.truncate(MAX_STOCK);
        out
    }
}

/// The shop screen's content.
#[derive(Clone, Debug, PartialEq)]
pub struct ShopView {
    pub entity: u32,
    pub name: String,
    pub title: String,
    /// The player's coins, in copper.
    pub purse: u32,
    pub sells: Vec<Line>,
    /// What the trader would buy from the player: `count` is how many the player holds, `price`
    /// is per item.
    pub buys: Vec<Line>,
}

impl Codec for ShopView {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.entity as u64);
        w.str(&self.name);
        w.str(&self.title);
        w.varint(self.purse as u64);
        self.sells.encode(w);
        self.buys.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(ShopView {
            entity: r.varint()? as u32,
            name: r.str()?,
            title: r.str()?,
            purse: r.varint()? as u32,
            sells: Vec::decode(r)?,
            buys: Vec::decode(r)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::npc::{npc, residents};
    use crate::rpg::world::index::PlanIndex;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn standing_moves_prices_both_ways() {
        use crate::rpg::world::planner::{PlanConfig, plan};
        use crate::rpg::world::terrain::FakeTerrain;
        let plan = plan(3, &mut FakeTerrain { seed: 3 }, &PlanConfig::default());
        let index = crate::rpg::world::index::PlanIndex::build(&plan);
        let (npc, kingdom) = plan
            .settlements
            .iter()
            .find_map(|s| {
                let layout = index.layout(s.id)?;
                let n = crate::rpg::npc::residents(&plan, layout).into_iter().filter_map(|id| crate::rpg::npc::npc(&plan, layout, id)).find(|n| n.profession == Profession::Blacksmith)?;
                Some((n, plan.kingdom(s.kingdom)?))
            })
            .unwrap();
        let base = Shop::of(&npc, kingdom, 1);
        let mut dear = base.clone();
        dear.reprice(1.5);
        let mut cheap = base.clone();
        cheap.reprice(0.85);
        for ((b, d), c) in base.sells.iter().zip(&dear.sells).zip(&cheap.sells) {
            assert!(d.price >= b.price && c.price <= b.price);
        }
        let item = "minecraft:iron_ingot";
        assert!(dear.buy_price(item) <= base.buy_price(item) && cheap.buy_price(item) >= base.buy_price(item));
    }

    #[test]
    fn traders_stock_and_buy() {
        let plan = plan(31, &mut FakeTerrain { seed: 31 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let mut seen = 0;
        for s in &plan.settlements {
            let layout = index.layout(s.id).unwrap();
            let k = plan.kingdom(s.kingdom).unwrap();
            for id in residents(&plan, layout) {
                let n = npc(&plan, layout, id).unwrap();
                let shop = Shop::of(&n, k, 4);
                if !n.profession.trades() {
                    assert!(shop.sells.is_empty());
                    continue;
                }
                seen += 1;
                assert!(shop.sells.len() >= 4, "{:?}", n.profession);
                assert_eq!(shop, Shop::of(&n, k, 4), "same stock all day");
                for l in &shop.sells {
                    // Never buy back for more than it sells.
                    if let Some(b) = shop.buy_price(&l.item) {
                        assert!(b * l.count < l.price, "{} {} {}", l.item, b, l.price);
                    }
                }
                let view = ShopView { entity: 1, name: n.full_name(), title: "x".into(), purse: 42, sells: shop.sells.clone(), buys: vec![] };
                assert_eq!(ShopView::from_bytes(&view.to_bytes()).unwrap(), view);
            }
        }
        assert!(seen > 10);
    }

    #[test]
    fn smiths_buy_iron_not_bread() {
        let plan = plan(31, &mut FakeTerrain { seed: 31 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let (smith, k) = plan
            .settlements
            .iter()
            .find_map(|s| {
                let layout = index.layout(s.id)?;
                residents(&plan, layout)
                    .into_iter()
                    .map(|id| npc(&plan, layout, id).unwrap())
                    .find(|n| n.profession == Profession::Blacksmith)
                    .map(|n| (n, plan.kingdom(s.kingdom).unwrap()))
            })
            .unwrap();
        let shop = Shop::of(&smith, k, 0);
        assert!(shop.buy_price("minecraft:iron_ingot").is_some());
        assert!(shop.buy_price("minecraft:bread").is_none());
        let offers = shop.offers_for(&[("minecraft:iron_ingot".into(), 5), ("minecraft:bread".into(), 3), ("minecraft:iron_ingot".into(), 2)]);
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].count, 7);
    }
}
