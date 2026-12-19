use super::*;
use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;

// Generate minimal integer covers. Overkill on one piece cannot be spent
// on another. Large searches return an explicitly labelled feasible bound.
fn covers(
    d: &[u32; W],
    hp: u32,
    mask: u16,
    limit: usize,
    cancel: &AtomicBool,
) -> (Vec<Counts>, bool) {
    let mut ids: Vec<_> = enabled(mask).filter(|&i| d[i] > 0).collect();
    ids.sort_by_key(|&i| std::cmp::Reverse(d[i]));
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut visit = |x: Counts| {
        if cancel.load(Ordering::Relaxed) || result.len() >= limit {
            return ControlFlow::Break(());
        }
        if seen.insert(x) {
            result.push(x);
        }
        ControlFlow::Continue(())
    };
    // Visit single weapons and pairs first to avoid starving a weapon
    // when an unusually large selection hits the work budget.
    for (p, &i) in ids.iter().enumerate() {
        let mut x = [0; W];
        x[i] = u64::from(hp.div_ceil(d[i]));
        let _ = visit(x);
        for &j in &ids[p + 1..] {
            for n in 1..hp.div_ceil(d[i]) {
                x[i] = u64::from(n);
                x[j] = u64::from((hp - n * d[i]).div_ceil(d[j]));
                if visit(x).is_break() {
                    return (result, true);
                }
            }
            x[j] = 0;
        }
    }
    fn walk(
        ids: &[usize],
        d: &[u32; W],
        left: u32,
        mut x: Counts,
        visit: &mut impl FnMut(Counts) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        if let Some((&i, tail)) = ids.split_first() {
            let count = left.div_ceil(d[i]);
            x[i] = u64::from(count);
            visit(x)?;
            if !tail.is_empty() {
                for n in (0..count).rev() {
                    x[i] = u64::from(n);
                    walk(tail, d, left - n * d[i], x, visit)?;
                }
            }
        }
        ControlFlow::Continue(())
    }
    let limited = ids.len() > 2 && walk(&ids, d, hp, [0; W], &mut visit).is_break();
    (result, limited)
}

fn add(a: Counts, b: Counts, n: u64) -> Counts {
    std::array::from_fn(|i| a[i] + b[i] * n)
}
fn kinds(x: Counts) -> usize {
    x.iter().filter(|&&n| n > 0).count()
}
fn score(b: &Bill) -> (Status, bool, u64, u64, u64) {
    let (s, sulfur, coal, n) = b.score();
    (s, b.need[FIRE] > 0, sulfur, coal, n)
}
#[derive(Clone, Copy)]
struct State {
    total: Counts,
    parent: Option<usize>,
}

impl State {
    // Only surviving prefixes enter the history. Recover individual row
    // counts from the differences between consecutive cumulative totals.
    fn allocation(mut self, history: &[(usize, State)], rows: usize) -> Vec<Counts> {
        let mut result = vec![[0; W]; rows];
        while let Some(index) = self.parent {
            let (row, previous) = history[index];
            for (i, n) in result[row].iter_mut().enumerate() {
                *n += self.total[i] - previous.total[i];
            }
            self = previous;
        }
        result
    }
}

// Evaluate each bill once. Only the surviving prefix needs a stable
// expansion order, even when thousands of candidates compete for it.
fn retain_best(states: &mut Vec<State>, keep: usize, req: &Request) {
    if states.len() <= keep {
        return;
    }
    let mut ranked: Vec<_> = states
        .drain(..)
        .map(|s| {
            let bill = Bill::new(s.total, &req.stock, req.mixing);
            (kinds(s.total) > 1, score(&bill), s.total, s.parent)
        })
        .collect();
    ranked.select_nth_unstable(keep);
    ranked.truncate(keep);
    ranked.sort_unstable();
    states.extend(
        ranked
            .into_iter()
            .map(|(_, _, total, parent)| State { total, parent }),
    );
}

pub(super) fn mixed(
    req: &Request,
    rows: &[[u32; W]],
    cancel: &AtomicBool,
) -> (Option<Variant>, bool) {
    let mut states = vec![State {
        total: [0; W],
        parent: None,
    }];
    let mut history = Vec::new();
    let mut choices = HashMap::new();
    let mut limited = false;
    let mut budget = 160_000usize;
    for (idx, (g, d)) in req.goals.iter().zip(rows).enumerate() {
        let reduce = states.len() > 1 || g.qty > 1 || idx + 1 < rows.len();
        let opts = choices.entry((*d, g.hp, reduce)).or_insert_with(|| {
            let (mut opts, cut) = covers(d, g.hp * HP_SCALE, req.allowed, 6000, cancel);
            limited |= cut;
            if opts.len() > 200 && reduce {
                opts.sort_by_cached_key(|&x| score(&Bill::new(x, &req.stock, req.mixing)));
                let mut retained = 0;
                opts.retain(|&x| {
                    retained += 1;
                    retained <= 200 || kinds(x) == 1
                });
                limited |= retained > opts.len();
            }
            opts
        });
        if opts.is_empty() {
            return (None, limited);
        }
        let mut left = g.qty;
        while left > 0 {
            if cancel.load(Ordering::Relaxed) {
                return (None, true);
            }
            let step = if left > 32 || budget == 0 {
                limited = true;
                left
            } else {
                1
            };
            left -= step;
            if states.len() * opts.len() > 32000 {
                limited = true;
                retain_best(&mut states, (32000 / opts.len()).max(1), req);
            }
            let work = states.len() * opts.len();
            let mut next = HashMap::with_capacity(work);
            for state in states {
                if cancel.load(Ordering::Relaxed) {
                    return (None, true);
                }
                let parent = history.len();
                for &option in opts.iter() {
                    let total = add(state.total, option, u64::from(step));
                    next.entry(total).or_insert(parent);
                }
                history.push((idx, state));
            }
            budget = budget.saturating_sub(work);
            states = next
                .into_iter()
                .map(|(total, parent)| State {
                    total,
                    parent: Some(parent),
                })
                .collect();
            // Always retain one pure prefix per allowed weapon alongside
            // the best mixtures, even if they are expensive at this point.
            if left > 0 || idx + 1 < rows.len() {
                let keep = if budget == 0 {
                    10
                } else {
                    (20_000 / opts.len()).clamp(32, 400)
                };
                if states.len() > keep {
                    limited = true;
                    retain_best(&mut states, keep, req);
                }
            }
        }
    }
    let best = states
        .into_iter()
        .filter(|s| kinds(s.total) > 1)
        .map(|s| {
            let b = Bill::new(s.total, &req.stock, req.mixing);
            (s, b)
        })
        .min_by_key(|(s, b)| (score(b), s.total))
        .map(|(s, bill)| Variant {
            weapon: None,
            bill,
            estimated: true,
            allocation: s.allocation(&history, rows.len()),
        });
    (best, limited)
}

// A conditional plan must be bounded by a reported ingredient. For example,
// 650 powder permits one rocket if sulfur, pipes etc. can be confirmed.
// Do not turn the absence of a powder entry into an infinite supply.
struct Bounds<'a> {
    request: &'a Request,
    raw: [bool; W],
    components: [u32; W],
}
impl<'a> Bounds<'a> {
    fn new(request: &'a Request) -> Self {
        let mut raw = [false; W];
        let mut components = [0; W];
        for i in enabled(request.allowed) {
            let mut x = [0; W];
            x[i] = 1;
            let one = Bill::new(x, &[None; N], request.mixing);
            raw[i] = (SULFUR..N).any(|j| one.need[j] > 0 && request.stock[j].is_some());
            for j in i + 1..SULFUR {
                if one.need[j] > 0 && request.stock[j].unwrap_or(0) > 0 {
                    components[i] |= 1 << j;
                }
            }
        }
        Self {
            request,
            raw,
            components,
        }
    }
    fn check(&self, x: Counts) -> Option<(bool, bool, Bill)> {
        let req = self.request;
        let b = Bill::new(x, &req.stock, req.mixing);
        if b.status == Status::Short {
            return None;
        }
        let direct = (0..W).all(|i| x[i] <= req.stock[i].unwrap_or(0));
        if b.status != Status::Ready {
            for (i, &n) in x.iter().enumerate() {
                if n <= req.stock[i].unwrap_or(0) || self.raw[i] {
                    continue;
                }
                if !(i + 1..SULFUR).any(|j| self.components[i] & (1 << j) != 0 && b.made[j] == 0) {
                    return None;
                }
            }
        }
        Some((
            direct && x[FIRE] == 0,
            b.status == Status::Ready && x[FIRE] == 0,
            b,
        ))
    }
}
impl Capacity {
    fn record(&mut self, n: u64, loadout: Counts, (direct, safe, b): (bool, bool, Bill)) {
        if direct {
            self.now = self.now.max(n);
        }
        if safe {
            self.crafted = self.crafted.max(n);
        }
        if n > self.possible || (n == self.possible && safe) {
            self.possible = n;
            self.checks = b.missing;
            self.loadout = loadout;
        }
    }
}

pub(super) fn capacity(t: Target, req: &Request, cancel: &AtomicBool) -> Capacity {
    let d = t.damage(req.catapult);
    let hp = t.hp() * HP_SCALE;
    let bounds = Bounds::new(req);
    let mut mask = req.allowed;
    for i in enabled(req.allowed) {
        let mut one = [0; W];
        one[i] = 1;
        if bounds.check(one).is_none() {
            mask &= !(1 << i);
        }
    }
    let (mut opts, cut) = covers(&d, hp, mask, 2400, cancel);
    let mut out = Capacity {
        limited: cut,
        ..Capacity::default()
    };
    opts.retain(|&x| bounds.check(x).is_some());
    if opts.is_empty() {
        return out;
    }
    opts.sort_by_cached_key(|&x| {
        (
            kinds(x) > 1,
            score(&Bill::new(x, &req.stock, req.mixing)),
            x,
        )
    });
    if opts.len() > 180 {
        out.limited = true;
        opts.truncate(180);
    }
    // Fast lower bounds for large stocks. For one cover the three binary
    // searches are exact. Combine other finished stock with each candidate.
    let mut finished = [0; W];
    let mut n = 0;
    for i in enabled(mask).filter(|&i| d[i] > 0 && i != FIRE) {
        let cost = u64::from(hp.div_ceil(d[i]));
        let count = req.stock[i].unwrap_or(0) / cost;
        finished[i] = count * cost;
        n += count;
    }
    if n > 0 {
        out.record(n, finished, bounds.check(finished).unwrap());
    }
    for &x in &opts {
        if cancel.load(Ordering::Relaxed) {
            return out;
        }
        for mode in 0..3 {
            let valid = |k| {
                bounds
                    .check(add(finished, x, k))
                    .filter(|(direct, safe, _)| match mode {
                        0 => *direct,
                        1 => *safe,
                        _ => true,
                    })
            };
            let mut hi = 1;
            while hi < 1 << 40 && valid(hi).is_some() {
                hi *= 2;
            }
            let mut lo = hi / 2;
            while hi > lo + 1 {
                let mid = (lo + hi) / 2;
                if valid(mid).is_some() {
                    lo = mid
                } else {
                    hi = mid;
                }
            }
            if lo > 0
                && let Some(result) = valid(lo)
            {
                out.record(n + lo, add(finished, x, lo), result);
            }
        }
    }
    if opts.len() == 1 {
        return out;
    }
    // Count reachable aggregate weapon vectors, not orders of application.
    // Rebuild each bill against the original stock, including batch yields.
    let mut states = vec![[0; W]];
    let mut budget = 12000usize;
    for depth in 1.. {
        let mut next = Vec::new();
        let mut seen = HashSet::new();
        for &s in &states {
            if cancel.load(Ordering::Relaxed) {
                return out;
            }
            for &x in &opts {
                if budget == 0 {
                    out.limited = true;
                    return out;
                }
                budget -= 1;
                let total = add(s, x, 1);
                if seen.insert(total)
                    && let Some(result) = bounds.check(total)
                {
                    out.record(depth, total, result);
                    next.push(total);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        states = next;
    }
    out
}
