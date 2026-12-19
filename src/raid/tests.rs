use super::*;
use std::collections::HashSet;
fn compute(r: &Request) -> Report {
    r.solve(&AtomicBool::new(false))
}
fn plan(ids: &[usize], allowed: u16) -> Request {
    Request {
        allowed,
        goals: ids.iter().copied().map(Goal::full).collect(),
        ..Default::default()
    }
}
#[test]
fn catalog_integrity() {
    assert_eq!(targets().len(), 70);
    let mut keys = HashSet::new();
    for x in targets() {
        assert!(keys.insert((x.name, x.grade)));
        assert!(x.hp() > 0 && !x.title().is_empty());
        assert_eq!(x.grade.is_some(), x.icon.is_empty());
        let d = x.damage(true);
        for (i, &hit) in PROFILES[x.profile].1.iter().enumerate() {
            if hit == 0 {
                assert_eq!(d[i], 0);
            } else {
                assert_eq!((x.hp() * HP_SCALE).div_ceil(d[i]), hit, "{} {i}", x.name);
            }
        }
    }
    assert_eq!(ICONS.iter().collect::<HashSet<_>>().len(), N);
    for (index, &(id, count, parts)) in RECIPES.iter().enumerate() {
        assert_eq!(index, id);
        assert!(count > 0 && !parts.is_empty());
        for &(j, n) in parts {
            assert!(n > 0 && j > id && j < N);
        }
    }
}
#[test]
fn rustexplore_full_health() {
    let ids = [
        4, 5, 6, 0, 2, 3, 7, 8, 13, 14, 11, 12, 1, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
        27, 28, 29, 30, 31, 32, 33,
    ];
    let lines = include_str!("../../resources/raid/rustexplore.txt")
        .lines()
        .filter(|s| !s.starts_with('#'));
    assert_eq!(lines.clone().count(), ids.len());
    for (id, line) in ids.into_iter().zip(lines) {
        let mut cols = line.split('|');
        let name = cols.next().unwrap();
        assert_eq!(
            targets()[id].hp(),
            cols.next().unwrap().parse::<u32>().unwrap(),
            "{name}"
        );
        for (i, value) in cols.enumerate() {
            let mut r = plan(&[id], 1 << i);
            r.catapult = true;
            let report = compute(&r);
            if value == "-" {
                assert_eq!(report.unsupported, 1 << i);
            } else {
                assert_eq!(
                    report.plans[0].bill.need[i],
                    value.parse::<u64>().unwrap(),
                    "{name} {}",
                    english(i)
                );
            }
        }
    }
}
#[test]
fn rustexplore_individual_costs() {
    for (id, w, hits, s, c) in [
        (23, ROCKET, 4, 5600, 7800),
        (23, C4, 2, 4400, 6000),
        (23, SATCHEL, 10, 4800, 7200),
        (23, AMMO, 182, 4550, 5460),
        (23, BEAN, 46, 5520, 8280),
        (1, ROCKET, 3, 4200, 5850),
        (1, SATCHEL, 9, 4320, 6480),
    ] {
        let b = &compute(&plan(&[id], 1 << w)).plans[0].bill;
        assert_eq!((b.need[w], b.need[SULFUR], b.need[COAL]), (hits, s, c));
    }
}
#[test]
fn shared_inventory_and_recipe_switch() {
    let mut r = plan(&[1, 23], 1);
    r.stock[ROCKET] = Some(2);
    for (mix, c) in [(false, 9750), (true, 6500)] {
        r.mixing = mix;
        let b = &compute(&r).plans[0].bill;
        assert_eq!(
            (
                b.need[0],
                b.used[0],
                b.made[0],
                b.need[SULFUR],
                b.need[COAL]
            ),
            (7, 2, 5, 7000, c)
        );
        assert_eq!((b.need[PIPE], b.need[HQ], b.need[SCRAP]), (10, 20, 200));
    }
    r.stock[ROCKET] = Some(7);
    assert_eq!(compute(&r).plans[0].bill.status, Status::Ready);
    r.goals.clear();
    let result = compute(&r);
    assert_eq!(result.capacity[&4].now, 1);
    assert_eq!(result.capacity[&1].now, 2);
    r.stock = [None; N];
    assert!(compute(&r).capacity.is_empty());
}
#[test]
fn check_unknown_zero_and_components() {
    let mut r = plan(&[1], 1);
    r.stock[ROCKET] = Some(2);
    r.stock[SULFUR] = Some(1400);
    let b = &compute(&r).plans[0].bill;
    assert_eq!(b.status, Status::Check);
    assert_eq!(b.missing[PIPE], 2);
    r.stock[COAL] = Some(0);
    assert_eq!(compute(&r).plans[0].bill.status, Status::Short);
    r.stock[PIPE] = Some(0);
    r.stock[POWDER] = Some(650);
    r.stock[METAL] = Some(100);
    r.stock[FUEL] = Some(30);
    assert_eq!(compute(&r).plans[0].bill.missing[PIPE], 2);
    r.stock[HQ] = Some(4);
    r.stock[SCRAP] = Some(40);
    let b = &compute(&r).plans[0].bill;
    assert_eq!(b.status, Status::Ready);
    assert_eq!(b.missing[PIPE], 0);
    r.stock[PIPE] = Some(2);
    assert_eq!(compute(&r).plans[0].bill.need[HQ], 0);
}
#[test]
fn shared_intermediates_and_batch_rounding() {
    let mut x = [0; W];
    x[ROCKET] = 1;
    let mut stock = [None; N];
    stock[POWDER] = Some(150);
    for (mix, c) in [(false, 1500), (true, 1000)] {
        let b = Bill::new(x, &stock, mix);
        assert_eq!(
            (b.need[POWDER], b.made[POWDER], b.need[SULFUR], b.need[COAL]),
            (650, 500, 1100, c)
        );
    }
    let mut r = plan(&[1, 1], 1 << AMMO);
    for g in &mut r.goals {
        g.hp = 1;
    }
    let b = &compute(&r).plans[0].bill;
    assert_eq!((b.need[AMMO], b.made[AMMO], b.need[SULFUR]), (2, 2, 50));
    x[ROCKET] = 0;
    x[BEAN] = 1;
    x[SATCHEL] = 1;
    stock[BEAN] = Some(1);
    let b = Bill::new(x, &stock, false);
    assert_eq!((b.need[BEAN], b.made[BEAN]), (5, 4));
}
#[test]
fn hp_boundaries_and_launch_mode() {
    let mut r = plan(&[1], 1 << C4);
    for (hp, c) in [(439, 1), (440, 1), (441, 2)] {
        r.goals[0].hp = hp;
        assert_eq!(compute(&r).plans[0].bill.need[C4], c);
    }
    let mut r = plan(&[23], 1 << PROPANE);
    assert_eq!(compute(&r).plans[0].bill.need[PROPANE], 7);
    r.catapult = true;
    assert_eq!(compute(&r).plans[0].bill.need[PROPANE], 4);
    let report = compute(&plan(&[23], ALL));
    assert_ne!(report.unsupported & (1 << FIRE), 0);
    assert!(report.limited);
}
#[test]
fn mixed_history_reconstructs_split_and_repeated_rows() {
    let mut r = plan(&[1, 23, 1, 23], 3);
    r.goals[0].qty = 2;
    r.goals[1].hp = 140;
    r.goals[3].qty = 34;
    let report = compute(&r);
    assert!(report.limited);
    let mix = report.plans.iter().find(|p| p.weapon.is_none()).unwrap();
    assert_eq!(mix.allocation.len(), r.goals.len());
    let mut total = [0; W];
    for (goal, counts) in r.goals.iter().zip(&mix.allocation) {
        let damage = targets()[goal.id].damage(r.catapult);
        let mut sum = 0;
        for i in 0..W {
            total[i] += counts[i];
            sum += counts[i] * u64::from(damage[i]);
        }
        assert!(sum >= u64::from(goal.hp * HP_SCALE) * u64::from(goal.qty));
    }
    assert_eq!(Bill::new(total, &r.stock, r.mixing).need, mix.bill.need);
}

#[test]
#[ignore = "release benchmark for separate full-health stone wall rows"]
fn split_row_benchmark() {
    for n in [1, 10, 50, 100, 200] {
        let mut r = plan(&vec![23; n], STANDARD);
        r.mixing = true;
        let start = std::time::Instant::now();
        let report = compute(&r);
        println!(
            "{n} rows: {:?}, limited: {}",
            start.elapsed(),
            report.limited
        );
        assert_eq!(report.plans.len(), 5);
    }
}

#[test]
fn compare_pure_and_mixed() {
    let mut r = plan(&[1], 3);
    let result = compute(&r);
    assert_eq!(result.plans.len(), 3);
    assert_eq!(result.plans[0].weapon, None);
    assert_eq!(result.plans[0].bill.need[SULFUR], 3600);
    r.stock[ROCKET] = Some(2);
    let result = compute(&r);
    assert_eq!(result.plans[0].weapon, Some(ROCKET));
    assert_eq!(result.plans[0].bill.need[SULFUR], 1400);
    assert_eq!(result.plans[1].bill.need[SULFUR], 2200);
    r.stock[TECH] = Some(0);
    assert_eq!(compute(&r).plans[1].bill.status, Status::Short);
}
#[test]
fn reverse_limits() {
    let mut r = plan(&[], 1);
    r.stock[SULFUR] = Some(4200);
    let c = compute(&r).capacity[&1];
    assert_eq!(
        (c.now, c.crafted, c.possible, c.checks[COAL]),
        (0, 0, 1, 5850)
    );
    r.stock = [None; N];
    r.stock[POWDER] = Some(1950);
    assert_eq!(compute(&r).capacity[&1].possible, 1);
    r.stock[EXP] = Some(30);
    r.stock[PIPE] = Some(6);
    assert_eq!(compute(&r).capacity[&1].crafted, 1);
    r.stock = [None; N];
    r.allowed = 3;
    r.stock[C4] = Some(3);
    r.stock[ROCKET] = Some(3);
    let c = compute(&r).capacity[&1];
    assert_eq!(c.now, 3);
    assert!(!c.limited);
}
#[test]
fn shared_stock_matches_brute_force() {
    for rockets in 0..=6 {
        for c4 in 0..=4 {
            let mut r = plan(&[1, 1], 3);
            r.stock[C4] = Some(c4);
            r.stock[ROCKET] = Some(rockets);
            let mut expected = u64::MAX;
            for a in 0..=3u64 {
                for b in 0..=2u64 {
                    for c in 0..=3u64 {
                        for d in 0..=2u64 {
                            if 220 * a + 440 * b >= 600 && 220 * c + 440 * d >= 600 {
                                expected = expected.min(
                                    (a + c).saturating_sub(rockets) * 1400
                                        + (b + d).saturating_sub(c4) * 2200,
                                );
                            }
                        }
                    }
                }
            }
            let result = compute(&r);
            assert!(!result.limited);
            assert_eq!(result.plans[0].bill.need[SULFUR], expected);
        }
    }
}
