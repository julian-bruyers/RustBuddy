//! SDR transfer functions. Only the settings editor and display transitions
//! need to evaluate these functions. No frame or image data is required.
use crate::{
    config::{Config, Key},
    i18n::t,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[cfg(test)]
mod tests;

pub const INPUT: [u8; 17] = [
    0, 2, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 160, 192, 224, 255,
];
pub const LAST: usize = INPUT.len() - 1;
type Knots = [i16; INPUT.len()];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    pub shadows: u8,
    pub contrast: u8,
    pub focus: u8,
    pub black: u8,
    pub protection: u8,
    pub rgb: [i16; 3],
    // Master plus independent R/G/B corrections in output levels.
    offsets: [Knots; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub gamma: u16,
    pub tuning: Tuning,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Saved {
    pub name: String,
    pub profile: Profile,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Night {
    pub tuning: Tuning,
    pub selected: usize,
    pub presets: Arc<Vec<Saved>>,
    pub shortcuts: [Key; 2],
}

pub const BUILTINS: usize = 4;
fn names() -> [&'static str; BUILTINS] {
    [
        t().night_default,
        t().night_vision,
        t().deep_night,
        t().cave,
    ]
}
fn factory(i: usize) -> Profile {
    let (gamma, shadows, contrast, focus, black, protection, rgb) = match i {
        1 => (115, 48, 48, 78, 3, 100, [0, 0, -12]),
        2 => (120, 75, 82, 94, 4, 100, [0, 0, -24]),
        3 => (145, 56, 30, 44, 6, 78, [0, 0, 0]),
        _ => (140, 0, 0, 0, 0, 0, [0, 0, 0]),
    };
    Profile {
        gamma,
        tuning: Tuning {
            shadows,
            contrast,
            focus,
            black,
            protection,
            rgb,
            ..Tuning::default()
        },
    }
}

impl Profile {
    fn valid(&self) -> bool {
        let p = &self.tuning;
        (100..=250).contains(&self.gamma)
            && p.shadows <= 100
            && p.focus <= 100
            && p.contrast <= 100
            && p.black <= 32
            && p.protection <= 100
            && p.rgb.iter().all(|n| (-100..=100).contains(n))
            && p.offsets.iter().all(|row| {
                row[0] == 0 && row[LAST] == 0 && row.iter().all(|n| (-255..=255).contains(n))
            })
    }
    // A lower shoulder keeps highlights untouched. Every boost consumes a
    // fraction of the remaining headroom, so adjacent levels cannot invert.
    fn base(&self, x: f64, channel: usize) -> f64 {
        let t = &self.tuning;
        let ceiling = 255. - 0.63 * f64::from(t.protection);
        if x >= ceiling || x == 0. {
            return x;
        }
        let mut y = ceiling * (x / ceiling).powf(100. / f64::from(self.gamma));
        // Preserve the near-black floor around 4/255 seen in night scenes.
        let above = (x - 4.).max(0.);
        let width = 4. + 48. * (1. - f64::from(t.focus) / 100.);
        let lift = f64::from(t.black) / ceiling * (x / 4.).min(1.)
            + 0.0032 * f64::from(t.shadows) * (1. - (-above / width).exp())
            + 0.0016 * f64::from(t.contrast) * (above / 4.).min(1.);
        y += (ceiling - y) * lift;
        if channel > 0 {
            y += f64::from(t.rgb[channel - 1]) / 100. * y * (1. - y / ceiling);
        }
        y
    }
    pub fn knots(&self, channel: usize) -> Knots {
        let mut row = [0; INPUT.len()];
        for i in 1..LAST {
            let master = self.tuning.offsets[0][i];
            let local = if channel == 0 {
                0
            } else {
                self.tuning.offsets[channel][i]
            };
            let value = self.base(f64::from(INPUT[i]), channel).round() as i16 + master + local;
            row[i] = value.clamp(row[i - 1], 254);
        }
        row[LAST] = 255;
        row
    }
    pub fn set_point(&mut self, channel: usize, i: usize, value: i16) {
        if !(1..LAST).contains(&i) {
            return;
        }
        let row = self.knots(channel);
        let value = value.clamp(row[i - 1], row[i + 1].min(254));
        let base = self.base(f64::from(INPUT[i]), channel).round() as i16;
        let master = if channel == 0 {
            0
        } else {
            self.tuning.offsets[0][i]
        };
        self.tuning.offsets[channel][i] = (value - base - master).clamp(-255, 255);
    }
    pub fn clear(&mut self, channel: usize) {
        self.tuning.offsets[channel] = [0; INPUT.len()]
    }
    pub fn neutral(&self) -> bool {
        let t = &self.tuning;
        self.gamma == 100
            && t.black == 0
            && t.shadows == 0
            && t.contrast == 0
            && t.rgb == [0; 3]
            && t.offsets == [[0; INPUT.len()]; 4]
    }
    pub fn ramp(&self, channel: usize, original: &[u16], out: &mut [u16]) {
        let custom = self.tuning.offsets[0] != [0; INPUT.len()]
            || self.tuning.offsets[channel] != [0; INPUT.len()];
        let knots = custom.then(|| self.knots(channel));
        for (&v, y) in original.iter().zip(out) {
            let x = f64::from(v) / 257.;
            let level = if let Some(knots) = &knots {
                let i = INPUT.partition_point(|&n| f64::from(n) < x).clamp(1, LAST);
                let a = f64::from(INPUT[i - 1]);
                let f = (x - a) / (f64::from(INPUT[i]) - a);
                f64::from(knots[i - 1]) + f * f64::from(knots[i] - knots[i - 1])
            } else {
                self.base(x, channel)
            };
            *y = (level * 257.).round() as u16;
        }
    }
}

impl Night {
    pub fn count(&self) -> usize {
        BUILTINS + self.presets.len()
    }
    pub fn name(&self, i: usize) -> &str {
        if i < BUILTINS {
            names()[i]
        } else {
            &self.presets[i - BUILTINS].name
        }
    }
    pub fn profile(&self, i: usize) -> Profile {
        if i < BUILTINS {
            factory(i)
        } else {
            self.presets[i - BUILTINS].profile
        }
    }
    pub fn validate(&self, gamma: u16) -> Result<()> {
        ensure!(
            self.selected < self.count()
                && self.presets.len() <= 64
                && Profile {
                    gamma,
                    tuning: self.tuning
                }
                .valid(),
            t().invalid_config
        );
        for (i, p) in self.presets.iter().enumerate() {
            ensure!(p.profile.valid(), t().invalid_config);
            self.check(&p.name, Some(i))?;
        }
        Ok(())
    }
    pub fn check(&self, name: &str, except: Option<usize>) -> Result<()> {
        ensure!(
            !name.trim().is_empty()
                && name.chars().count() <= 40
                && !name.chars().any(|c| c.is_control() || c == '&'),
            t().name_rule
        );
        let key = name.trim().to_lowercase();
        ensure!(
            !self
                .presets
                .iter()
                .enumerate()
                .any(|(i, p)| Some(i) != except && p.name.trim().to_lowercase() == key),
            t().duplicate
        );
        Ok(())
    }
}
impl Config {
    pub fn profile(&self) -> Profile {
        Profile {
            gamma: self.gamma,
            tuning: self.night.tuning,
        }
    }
    pub fn choose_night(&mut self, index: usize) {
        if index >= self.night.count() {
            return;
        }
        let p = self.night.profile(index);
        self.gamma = p.gamma;
        self.night.tuning = p.tuning;
        self.night.selected = index;
    }
    pub fn cycle_night(&mut self, back: bool) {
        let n = self.night.count();
        self.choose_night((self.night.selected + if back { n - 1 } else { 1 }) % n);
    }
    pub fn save_night(&mut self, name: &str, new: bool) -> Result<()> {
        let name = name.trim();
        let profile = self.profile();
        let n = &mut self.night;
        let index = if new {
            None
        } else {
            Some(
                n.selected
                    .checked_sub(BUILTINS)
                    .ok_or_else(|| anyhow::anyhow!(t().save_first))?,
            )
        };
        n.check(name, index)?;
        ensure!(
            !(0..BUILTINS).any(|i| n.name(i).to_lowercase() == name.to_lowercase()),
            t().duplicate
        );
        let item = Saved {
            name: name.into(),
            profile,
        };
        if let Some(i) = index {
            Arc::make_mut(&mut n.presets)[i] = item
        } else {
            ensure!(n.presets.len() < 64, t().too_many);
            n.selected = n.count();
            Arc::make_mut(&mut n.presets).push(item);
        }
        Ok(())
    }
}
