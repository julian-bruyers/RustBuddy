use super::Action::*;
use super::*;
fn send(state: &mut State, a: Action) {
    drop(state.update(a));
}
#[test]
fn shared_state_and_stale_answers() {
    let mut s = State::new(false);
    send(&mut s, Add(1));
    let old = s.cancel.clone();
    send(&mut s, Quantity(0, "2".into()));
    send(&mut s, Mode(true));
    send(&mut s, EditHp(0));
    send(&mut s, Hp(1, "120".into()));
    send(&mut s, Weapons(1));
    assert_eq!(s.request.goals.len(), 2);
    assert_eq!(s.request.goals[0], Goal::full(1));
    assert_eq!(s.request.goals[1].hp, 120);
    assert!(old.load(Ordering::Relaxed));
    send(&mut s, Calculated(old, Some(Arc::default())));
    assert!(s.report.is_none());
    let token = s.cancel.clone();
    let result = Arc::new(s.request.solve(&token));
    assert_eq!(result.plans[0].bill.need[ROCKET], 4);
    send(&mut s, Calculated(token, Some(result.clone())));
    send(&mut s, Filter(3 << SULFUR));
    send(&mut s, Mode(false));
    assert!(Arc::ptr_eq(s.report.as_ref().unwrap(), &result));
    send(&mut s, Quantity(0, "".into()));
    assert!(!s.pending && s.report.is_none() && !s.valid());
    send(&mut s, Quantity(0, "3".into()));
    assert!(s.pending);
    send(&mut s, Remove(0));
    assert_eq!(s.request.goals[0].hp, 120);
}
#[test]
fn inventory_and_clear() {
    let mut s = State::new(true);
    assert!(!s.advanced && s.valid());
    send(&mut s, AddStock(AMMO));
    send(&mut s, AddStock(AMMO));
    assert_eq!(s.inventory, vec![SULFUR, COAL, AMMO]);
    send(&mut s, Stock(AMMO, "-1".into()));
    assert!(!s.valid());
    send(&mut s, Stock(AMMO, "0".into()));
    assert_eq!(s.request.stock[AMMO], Some(0));
    send(&mut s, RemoveStock(AMMO));
    assert_eq!(s.request.stock[AMMO], None);
    send(&mut s, Add(23));
    send(&mut s, Reset);
    assert!(s.mixing() && s.request.goals.is_empty() && s.valid());
}
