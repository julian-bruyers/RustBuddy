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
#[derive(Clone)]
struct State {
    total: Counts,
    parts: Vec<Counts>,
}

pub(super) fn mixed(
    req: &Request,
    rows: &[[u32; W]],
    cancel: &AtomicBool,
) -> (Option<Variant>, bool) {
    let mut states = vec![State {
        total: [0; W],
        parts: vec![[0; W]; rows.len()],
    }];
    let mut limited = false;
    let mut budget = 160_000usize;
    for (idx, (g, d)) in req.goals.iter().zip(rows).enumerate() {
        let (mut opts, cut) = covers(d, g.hp * HP_SCALE, req.allowed, 6000, cancel);
        limited |= cut;
        if opts.is_empty() {
            return (None, limited);
        }
        if opts.len() > 200 && (states.len() > 1 || g.qty > 1 || idx + 1 < rows.len()) {
            opts.sort_by_cached_key(|&x| score(&Bill::new(x, &req.stock, req.mixing)));
            let mut retained = 0;
            opts.retain(|&x| {
                retained += 1;
                retained <= 200 || kinds(x) == 1
            });
            limited |= retained > opts.len();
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
            let mut next = HashMap::new();
            if states.len() * opts.len() > 32000 {
                limited = true;
                states.sort_by_cached_key(|s| {
                    (
                        kinds(s.total) > 1,
                        score(&Bill::new(s.total, &req.stock, req.mixing)),
                        s.total,
                    )
                });
                states.truncate((32000 / opts.len()).max(1));
            }
            for state in &states {
                if cancel.load(Ordering::Relaxed) {
                    return (None, true);
                }
                for &option in &opts {
                    let total = add(state.total, option, u64::from(step));
                    next.entry(total).or_insert_with(|| {
                        let mut parts = state.parts.clone();
                        parts[idx] = add(parts[idx], option, u64::from(step));
                        State { total, parts }
                    });
                }
            }
            budget = budget.saturating_sub(states.len() * opts.len());
            states = next.into_values().collect();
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
                    states.sort_by_cached_key(|s| {
                        (
                            kinds(s.total) > 1,
                            score(&Bill::new(s.total, &req.stock, req.mixing)),
                            s.total,
                        )
                    });
                    states.truncate(keep);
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
            allocation: s.parts,
        });
    (best, limited)
}
