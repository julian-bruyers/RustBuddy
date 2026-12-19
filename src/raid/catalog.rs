//! Vanilla PC. Reference counts, assumptions and sources: doc/wiki/raid.md.
use crate::i18n::t;

pub const HP_SCALE: u32 = 1_000_000;
pub const N: usize = 24;
pub const W: usize = 9;
pub const STANDARD: u16 = 0b1111;
pub const ALL: u16 = (1 << W) - 1;
pub const ROCKET: usize = 0;
pub const C4: usize = 1;
pub const SATCHEL: usize = 2;
pub const AMMO: usize = 3;
pub const BEAN: usize = 4;
pub const FIRE: usize = 7;
pub const PROPANE: usize = 8;
pub const EXP: usize = 9;
pub const STASH: usize = 10;
pub const POWDER: usize = 11;
pub const FUEL: usize = 12;
pub const PIPE: usize = 13;
pub const TANK: usize = 14;
pub const SULFUR: usize = 15;
pub const COAL: usize = 16;
pub const METAL: usize = 17;
pub const CLOTH: usize = 18;
pub const FAT: usize = 19;
pub const TECH: usize = 20;
pub const ROPE: usize = 21;
pub const HQ: usize = 22;
pub const SCRAP: usize = 23;
pub const ICONS: [&str; N] = [
    "ammo.rocket.basic",
    "explosive.timed",
    "explosive.satchel",
    "ammo.rifle.explosive",
    "grenade.beancan",
    "grenade.f1",
    "ammo.rocket.hv",
    "ammo.rocket.fire",
    "catapult.ammo.explosive",
    "explosives",
    "stash.small",
    "gunpowder",
    "lowgradefuel",
    "metalpipe",
    "propanetank",
    "sulfur",
    "charcoal",
    "metal.fragments",
    "cloth",
    "fat.animal",
    "techparts",
    "rope",
    "metal.refined",
    "scrap",
];
pub fn item(i: usize) -> &'static str {
    t().raid_items.split('|').nth(i).unwrap()
}
pub fn english(i: usize) -> &'static str {
    [
        "Rocket",
        "C4 Timed Explosive Charge",
        "Satchel Charge",
        "Explosive 5.56 Ammo",
        "Beancan Grenade",
        "F1 Grenade",
        "HV Rocket",
        "Incendiary Rocket",
        "Propane Bomb",
        "Explosives",
        "Small Stash",
        "Gun Powder",
        "Low Grade Fuel",
        "Metal Pipe",
        "Empty Propane Tank",
        "Sulfur",
        "Charcoal",
        "Metal Fragments",
        "Cloth",
        "Animal Fat",
        "Tech Trash",
        "Rope",
        "HQM",
        "Scrap",
    ][i]
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub name: &'static str,
    pub icon: &'static str,
    pub grade: Option<usize>,
    pub label: usize,
    pub profile: usize,
}
impl Target {
    pub fn title(self) -> String {
        let name = t().raid_objects.split('|').nth(self.label).unwrap();
        if let Some(g) = self.grade {
            format!("{} · {}", name, t().raid_grades.split('|').nth(g).unwrap())
        } else {
            name.into()
        }
    }
    pub fn hp(self) -> u32 {
        PROFILES[self.profile].0
    }
    pub fn search(self, q: &str) -> bool {
        let hay = format!(
            "{} {} {} {}",
            self.title(),
            self.name,
            match self.name {
                "Wall" => "mauer",
                "Floor ceiling" | "Triangle floor ceiling" => "decke",
                "Garage door" => "garagendoor garagentür",
                _ => "",
            },
            self.grade.map_or("", |g| [
                "wood wooden",
                "stone",
                "metal sheet",
                "armored hqm"
            ][g])
        )
        .to_lowercase();
        let compact = hay.replace(" · ", "").replace(' ', "");
        let german = self
            .grade
            .map_or("", |g| ["holz", "stein", "metall", "panzer"][g]);
        let alias = format!("{german}{}", self.title().split(' ').next().unwrap()).to_lowercase();
        q.split_whitespace()
            .all(|word| hay.contains(word) || compact.contains(word) || alias.contains(word))
    }
    // Damage in millionths of HP. Some profiles only have full-HP
    // breakpoints. Keep those exact and flag interpolation as estimated.
    pub fn damage(self, catapult: bool) -> [u32; W] {
        let (hp, hits) = PROFILES[self.profile];
        let mut d = hits.map(|n| {
            if n == 0 {
                0
            } else {
                (hp * HP_SCALE).div_ceil(n)
            }
        });
        let exact = match self.profile {
            0..=2 => [220375, 440000, 70000, 4000, 14500, 5000, 24000, 0, 0],
            3 => [550375, 1100000, 170000, 11250, 35000, 0, 0, 0, 0],
            4 => [137650, 275000, 51500, 2750, 11000, 2750, 0, 0, 0],
            5..=8 => [137575, 275000, 43500, 2507, 9000, 0, 0, 0, 0],
            9 | 10 => [247650, 495000, 91500, 5250, 19500, 4250, 0, 0, 0],
            _ => [0; W],
        };
        for i in 0..W {
            let value = if i == 5 && matches!(self.profile, 5..=8) {
                1_007_500
            } else {
                exact[i] * 1000
            };
            if value > 0 && (hp * HP_SCALE).div_ceil(value) == hits[i] {
                d[i] = value
            }
        }
        if !catapult {
            // A placed charge and a launched charge share an inventory.
            d[PROPANE] = 1000
                * match self.profile {
                    0..=2 => 132000,
                    3 => 330000,
                    4..=8 => 82500,
                    9..=11 => 148500,
                    _ => 0,
                };
        }
        d
    }
}
// RustExplore hard-side full-health breakpoints in ICONS order.
// Zero means no supported damage estimate, never a free raid.
pub const PROFILES: &[(u32, [u32; W])] = &[
    (250, [2, 1, 4, 63, 18, 50, 11, 0, 2]),
    (600, [3, 2, 9, 150, 42, 120, 25, 0, 3]),
    (1000, [5, 3, 15, 250, 69, 200, 42, 0, 5]),
    (200, [1, 1, 2, 18, 6, 23, 4, 21, 1]),
    (500, [4, 2, 10, 182, 46, 182, 32, 0, 4]),
    (1000, [8, 4, 23, 399, 112, 993, 67, 0, 8]),
    (2000, [15, 8, 46, 798, 223, 1986, 134, 0, 15]),
    (500, [4, 2, 12, 200, 56, 497, 34, 0, 4]),
    (350, [3, 2, 9, 140, 39, 348, 24, 0, 3]),
    (250, [2, 1, 3, 48, 13, 59, 9, 51, 2]),
    (500, [3, 2, 6, 96, 26, 118, 18, 101, 3]),
    (250, [2, 1, 4, 48, 17, 25, 9, 17, 2]),
    (500, [4, 2, 13, 167, 59, 286, 31, 200, 4]),
    (200, [1, 1, 1, 20, 4, 3, 2, 8, 1]),
];
pub fn targets() -> &'static [Target] {
    use std::sync::LazyLock;
    static DATA: LazyLock<Vec<Target>> = LazyLock::new(|| {
        let mut out = Vec::new();
        for (label, (name, icon, profile)) in [
            ("Sheet metal door", "door.hinged.metal", 0),
            ("Garage door", "wall.frame.garagedoor", 1),
            ("Armored door", "door.hinged.toptier", 2),
            ("Wooden door", "door.hinged.wood", 3),
            ("Sheet metal double door", "door.double.hinged.metal", 0),
            ("Armored double door", "door.double.hinged.toptier", 2),
            ("Wood double door", "door.double.hinged.wood", 3),
            ("Ladder hatch", "floor.ladder.hatch", 0),
            ("Triangle ladder hatch", "floor.triangle.ladder.hatch", 0),
            ("Armored ladder hatch", "floor.ladder.hatch.toptier", 2),
            (
                "Armored triangle ladder hatch",
                "floor.triangle.ladder.hatch.toptier",
                2,
            ),
            ("High external stone wall", "wall.external.high.stone", 4),
            ("High external wooden wall", "wall.external.high", 10),
            ("High external stone gate", "gates.external.high.stone", 4),
            ("High external wooden gate", "gates.external.high.wood", 10),
            ("Metal window bars", "wall.window.bars.metal", 7),
            ("Reinforced glass window", "wall.window.bars.toptier", 7),
            ("Wooden window bars", "wall.window.bars.wood", 9),
            ("Horizontal embrasure", "shutter.metal.embrasure.a", 12),
            ("Vertical embrasure", "shutter.metal.embrasure.b", 12),
            (
                "Strengthened glass window",
                "wall.window.glass.reinforced",
                8,
            ),
            ("Wood shutters", "shutter.wood.a", 13),
        ]
        .into_iter()
        .enumerate()
        {
            out.push(Target {
                label,
                name,
                icon,
                grade: None,
                profile,
            });
        }
        let base = out.len();
        for (i, name) in [
            "Wall",
            "Half wall",
            "Low wall",
            "Floor ceiling",
            "Triangle floor ceiling",
            "Roof",
            "Triangle roof",
            "Foundation",
            "Triangle foundation",
            "Doorway",
            "Window frame",
            "Wall frame",
        ]
        .into_iter()
        .enumerate()
        {
            let wood = if matches!(i, 0 | 2 | 3 | 4) { 11 } else { 9 };
            for (grade, profile) in [wood, 4, 5, 6].into_iter().enumerate() {
                out.push(Target {
                    name,
                    icon: "",
                    label: base + i,
                    grade: Some(grade),
                    profile,
                });
            }
        }
        out
    });
    &DATA
}
