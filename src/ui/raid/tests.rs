use super::Action::*;
use super::*;
fn send(state: &mut State, a: Action) {
    drop(state.update(a));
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
