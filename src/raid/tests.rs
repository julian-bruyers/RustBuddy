use super::*;
use std::collections::HashSet;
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
