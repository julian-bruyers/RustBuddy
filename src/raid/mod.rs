pub mod catalog;
pub mod crafting;
mod optimizer;
#[cfg(test)]
mod tests;
use catalog::*;
use crafting::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Goal {
    pub id: usize,
    pub hp: u32,
    pub qty: u32,
}
impl Goal {
    pub fn full(id: usize) -> Self {
        Self {
            id,
            hp: targets()[id].hp(),
            qty: 1,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Request {
    pub goals: Vec<Goal>,
    pub stock: Stock,
    pub allowed: u16,
    pub mixing: bool,
    pub catapult: bool,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            goals: vec![],
            stock: [None; N],
            allowed: STANDARD,
            mixing: false,
            catapult: false,
        }
    }
}
#[derive(Debug, Clone)]
pub struct Variant {
    pub weapon: Option<usize>,
    pub bill: Bill,
    pub estimated: bool,
    pub allocation: Vec<Counts>,
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Capacity {
    pub now: u64,
    pub crafted: u64,
    pub possible: u64,
    pub limited: bool,
    pub checks: Amounts,
    pub loadout: Counts,
}
#[derive(Default, Debug, Clone)]
pub struct Report {
    pub plans: Vec<Variant>,
    pub capacity: BTreeMap<usize, Capacity>,
    pub limited: bool,
    pub unsupported: u16,
}
pub fn enabled(mask: u16) -> impl Iterator<Item = usize> {
    (0..W).filter(move |&i| mask & (1 << i) != 0)
}
impl Request {
    pub fn solve(&self, cancel: &AtomicBool) -> Report {
        let mut report = Report::default();
        if self.goals.is_empty() {
            if self.stock.iter().any(Option::is_some) {
                for t in targets() {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    report
                        .capacity
                        .entry(t.profile)
                        .or_insert_with(|| optimizer::capacity(*t, self, cancel));
                }
            }
            return report;
        }
        let rows: Vec<_> = self
            .goals
            .iter()
            .map(|g| targets()[g.id].damage(self.catapult))
            .collect();
        let estimates = self.goals.iter().any(|g| g.hp != targets()[g.id].hp());
        for i in enabled(self.allowed) {
            if rows.iter().any(|d| d[i] == 0) {
                report.unsupported |= 1 << i;
                continue;
            }
            let mut total = [0; W];
            let mut allocation = Vec::new();
            for (g, d) in self.goals.iter().zip(&rows) {
                let mut count = [0; W];
                count[i] = u64::from((g.hp * HP_SCALE).div_ceil(d[i])) * u64::from(g.qty);
                total[i] += count[i];
                allocation.push(count);
            }
            report.plans.push(Variant {
                weapon: Some(i),
                bill: Bill::new(total, &self.stock, self.mixing),
                estimated: estimates || i == FIRE,
                allocation,
            });
        }
        if self.allowed.count_ones() > 1 {
            let (mix, limited) = optimizer::mixed(self, &rows, cancel);
            report.limited = limited;
            if let Some(plan) = mix {
                report.plans.push(plan);
            }
        }
        report.plans.sort_by_key(|v| {
            let (status, sulfur, coal, items) = v.bill.score();
            (status, v.bill.need[FIRE] > 0, sulfur, coal, items)
        });
        report
    }
}
