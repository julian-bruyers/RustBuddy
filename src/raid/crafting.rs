use super::catalog::*;
pub type Counts = [u64; W];
pub type Stock = [Option<u64>; N];
pub type Amounts = [u64; N];

#[derive(Debug, Clone)]
pub struct Bill {
    pieces: u64,
    pub need: Amounts,
    pub made: Amounts,
    pub used: Amounts,
    pub missing: Amounts,
    pub status: Status,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Status {
    Ready,
    Check,
    Short,
}

// Consumers precede their ingredients. Requirements from different branches
// meet before subtracting stock and rounding to whole batches.
type Recipe = (usize, u64, &'static [(usize, u64)]);
pub const RECIPES: [Recipe; 15] = [
    (ROCKET, 1, &[(PIPE, 2), (POWDER, 150), (EXP, 10)]),
    (C4, 1, &[(EXP, 20), (TECH, 2), (CLOTH, 5)]),
    (SATCHEL, 1, &[(BEAN, 4), (STASH, 1), (ROPE, 1)]),
    (AMMO, 2, &[(POWDER, 20), (SULFUR, 10), (METAL, 10)]),
    (BEAN, 1, &[(POWDER, 60), (METAL, 20)]),
    (5, 1, &[(POWDER, 30), (METAL, 25)]),
    (6, 1, &[(PIPE, 1), (POWDER, 100)]),
    (FIRE, 1, &[(PIPE, 2), (POWDER, 150), (FUEL, 75)]),
    (PROPANE, 1, &[(TANK, 1), (POWDER, 450), (FUEL, 20)]),
    (
        EXP,
        1,
        &[(POWDER, 50), (METAL, 10), (SULFUR, 10), (FUEL, 3)],
    ),
    (STASH, 1, &[(CLOTH, 10)]),
    (POWDER, 10, &[(SULFUR, 20), (COAL, 30)]),
    (FUEL, 4, &[(FAT, 3), (CLOTH, 1)]),
    (PIPE, 1, &[(HQ, 2), (SCRAP, 20)]),
    (TANK, 1, &[(METAL, 100), (SCRAP, 10)]),
];

impl Bill {
    pub fn new(counts: Counts, stock: &Stock, mixing: bool) -> Self {
        let mut b = Self {
            pieces: counts.iter().sum(),
            need: [0; N],
            used: [0; N],
            made: [0; N],
            missing: [0; N],
            status: Status::Ready,
        };
        b.need[..W].copy_from_slice(&counts);
        for &(i, yield_count, inputs) in &RECIPES {
            b.used[i] = b.need[i].min(stock[i].unwrap_or(0));
            let batches = (b.need[i] - b.used[i]).div_ceil(yield_count);
            b.made[i] = batches * yield_count;
            for &(j, n) in inputs {
                b.need[j] += batches * if mixing && j == COAL { 20 } else { n };
            }
        }
        let inventory = stock.iter().any(Option::is_some);
        for (i, &quantity) in stock.iter().enumerate().skip(SULFUR) {
            b.used[i] = b.need[i].min(quantity.unwrap_or(0));
            b.missing[i] = b.need[i] - b.used[i];
            if inventory && b.missing[i] > 0 {
                b.status = b.status.max(if quantity.is_some() {
                    Status::Short
                } else {
                    Status::Check
                });
            }
        }
        // A component is an alternative to its ingredients. Surface the
        // shortfall until the user has confirmed its replacement materials.
        for i in [PIPE, TANK] {
            let (_, _, inputs) = RECIPES[i];
            let craftable = inputs
                .iter()
                .map(|&(j, n)| {
                    let other = b.need[j] - b.made[i] * n;
                    stock[j].unwrap_or(0).saturating_sub(other) / n
                })
                .min()
                .unwrap_or_default();
            if inventory {
                b.missing[i] = b.made[i].saturating_sub(craftable);
            }
        }
        b
    }
    pub fn score(&self) -> (Status, u64, u64, u64) {
        (self.status, self.need[SULFUR], self.need[COAL], self.pieces)
    }
}
