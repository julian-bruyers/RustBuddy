use crate::i18n::t;
use crate::{
    config,
    platform::{string, wide},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Devices::Display::*, Graphics::Gdi::*, UI::ColorSystem::*};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub gdi: String,
    pub id: String,
    pub label: String,
    pub advanced: bool,
}

// Query the physical target instead of relying on a reusable DISPLAYn name.
pub fn screens() -> Result<Vec<Screen>> {
    unsafe {
        let (mut n, mut m) = (0, 0);
        ensure!(
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) == 0,
            t().display_failed
        );
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
        ensure!(
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut n,
                paths.as_mut_ptr(),
                &mut m,
                modes.as_mut_ptr(),
                null_mut()
            ) == 0,
            t().switching
        );
        let mut displays = vec![];
        for p in paths.iter().take(n as usize) {
            let src = p.sourceInfo;
            let dst = p.targetInfo;
            let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as _,
                    adapterId: src.adapterId,
                    id: src.id,
                },
                ..Default::default()
            };
            let header = |kind, size| DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: kind,
                size,
                adapterId: dst.adapterId,
                id: dst.id,
            };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: header(
                    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as _,
                ),
                ..Default::default()
            };
            let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
                header: header(
                    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                    size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as _,
                ),
                ..Default::default()
            };
            if DisplayConfigGetDeviceInfo(&mut name.header) != 0
                || DisplayConfigGetDeviceInfo(&mut target.header) != 0
            {
                continue;
            }
            let gdi = string(&name.viewGdiDeviceName);
            let id = string(&target.monitorDevicePath);
            let label = string(&target.monitorFriendlyDeviceName);
            let advanced = DisplayConfigGetDeviceInfo(&mut color.header) != 0
                || color.Anonymous.value & 2 != 0;
            displays.push(Screen {
                gdi,
                id,
                label,
                advanced,
            });
        }
        Ok(displays)
    }
}
pub fn screen(gdi: &str) -> Result<Screen> {
    let mut matching = screens()?.into_iter().filter(|s| s.gdi == gdi);
    let d = matching.next().context(t().missing)?;
    ensure!(!d.id.is_empty() && matching.next().is_none(), t().ambiguous);
    Ok(d)
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
struct Curve(Vec<u16>);
impl Curve {
    fn plausible(&self) -> bool {
        self.0.len() == 768 && self.0.as_chunks::<256>().0.iter().all(|c| c[255] > c[0])
    }
    fn adjusted(&self, profile: &crate::night::Profile) -> Self {
        let mut out = self.clone();
        for (c, (base, dst)) in self
            .0
            .as_chunks::<256>()
            .0
            .iter()
            .zip(out.0.as_chunks_mut::<256>().0.iter_mut())
            .enumerate()
        {
            profile.ramp(c + 1, base, dst);
        }
        out
    }
    #[cfg(test)]
    fn adjust(&self, amount: u16) -> Self {
        self.adjusted(&crate::night::Profile {
            gamma: amount,
            tuning: Default::default(),
        })
    }
    fn near(&self, other: &Self) -> bool {
        self.0.len() == 768
            && other.0.len() == 768
            && self
                .0
                .iter()
                .zip(&other.0)
                .all(|(a, b)| a.abs_diff(*b) <= 257)
    }
}
struct Dc(HDC);
impl Drop for Dc {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.0);
        }
    }
}
impl Screen {
    fn open(&self) -> Result<Dc> {
        let fresh = screen(&self.gdi)?;
        ensure!(fresh.id == self.id && !fresh.advanced, t().ambiguous);
        let device = wide(&self.gdi);
        let h = unsafe { CreateDCW(device.as_ptr(), device.as_ptr(), null(), null()) };
        ensure!(!h.is_null(), t().access);
        Ok(Dc(h))
    }
}
impl Dc {
    fn read(&self) -> Result<Curve> {
        let mut curve = vec![0u16; 768];
        ensure!(
            unsafe { GetDeviceGammaRamp(self.0, curve.as_mut_ptr().cast()) } != 0,
            t().unreadable
        );
        let curve = Curve(curve);
        ensure!(curve.plausible(), t().bad_curve);
        Ok(curve)
    }
    fn set(&self, curve: &Curve) -> Result<()> {
        ensure!(curve.plausible(), t().bad_curve);
        ensure!(
            unsafe { SetDeviceGammaRamp(self.0, curve.0.as_ptr().cast()) } != 0,
            t().driver
        );
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
struct Change {
    id: String,
    original: Curve,
    applied: Curve,
    amount: u16,
    #[serde(skip)]
    tuning: crate::night::Tuning,
    // Both ramps may be on the device if interrupted during a preset switch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous: Option<Curve>,
}
#[derive(PartialEq, Debug)]
enum Restore {
    Done,
    Undo,
    Conflict,
}
impl Change {
    fn matches(&self, screen: &Screen, cfg: &config::Config) -> bool {
        self.id == screen.id && self.amount == cfg.gamma && self.tuning == cfg.night.tuning
    }

    fn decision(&self, now: &Curve) -> Restore {
        if !self.original.plausible() || !self.applied.plausible() || !now.plausible() {
            Restore::Conflict
        } else if now == &self.original {
            Restore::Done
        } else if now == &self.applied
            || now.near(&self.applied)
            || self
                .previous
                .as_ref()
                .is_some_and(|p| p.plausible() && now.near(p))
        {
            Restore::Undo
        } else if now.near(&self.original) {
            Restore::Done
        } else {
            Restore::Conflict
        }
    }
}
#[derive(Default)]
pub struct Gamma {
    active: Option<Change>,
    pub requested: bool,
    pub error: Option<String>,
}
fn file() -> std::path::PathBuf {
    config::root().join("gamma-recovery.json")
}
impl Gamma {
    pub fn active(&self) -> bool {
        self.active.is_some() && self.error.is_none()
    }
    pub fn recover(&mut self) {
        if file().exists() {
            self.reset();
        }
    }
    pub fn reset(&mut self) {
        self.requested = false;
        self.error = self.restore().err().map(|e| e.to_string());
        if let Some(e) = &self.error {
            config::log(e);
        }
    }
    fn restore(&mut self) -> Result<()> {
        if self.active.is_none() && file().exists() {
            self.active = Some(serde_json::from_slice(&fs::read(file())?).context(t().backup)?);
        }
        if let Some(change) = self.active.as_ref() {
            let d = screens()?
                .into_iter()
                .find(|d| d.id == change.id)
                .context(t().disconnected)?;
            let dc = d.open()?;
            match change.decision(&dc.read()?) {
                Restore::Done => {}
                Restore::Undo => {
                    dc.set(&change.original)?;
                    ensure!(dc.read()?.near(&change.original), t().unconfirmed);
                }
                Restore::Conflict => {
                    bail!(t().external)
                }
            }
            if file().exists() {
                fs::remove_file(file())?;
            }
            self.active = None;
        }
        Ok(())
    }
    fn apply(&mut self, d: &Screen, profile: crate::night::Profile) -> Result<()> {
        let dc = d.open()?;
        let current = dc.read()?;
        let (original, previous) = if let Some(active) = &self.active {
            ensure!(
                active.id == d.id && active.decision(&current) != Restore::Conflict,
                t().external
            );
            (active.original.clone(), Some(current))
        } else {
            (current, None)
        };
        let applied = original.adjusted(&profile);
        ensure!(applied != original, t().ignored);
        let change = Change {
            id: d.id.clone(),
            original,
            applied,
            amount: profile.gamma,
            tuning: profile.tuning,
            previous,
        };
        config::atomic_write(&file(), &serde_json::to_vec(&change)?)?;
        self.active = Some(change);
        let c = self.active.as_mut().unwrap();
        dc.set(&c.applied)?;
        let actual = dc.read()?;
        ensure!(actual.near(&c.applied) && actual != c.original, t().ignored);
        c.applied = actual;
        c.previous = None;
        config::atomic_write(&file(), &serde_json::to_vec(c)?)?;
        Ok(())
    }
    pub fn sync(&mut self, d: Option<&Screen>, cfg: &config::Config) {
        if self.error.is_some() {
            return;
        }
        let target = d.filter(|s| self.requested && !s.advanced);
        if let (Some(old), Some(s)) = (&self.active, target)
            && old.matches(s, cfg)
        {
            return;
        }
        let target = target.filter(|_| cfg.gamma != 100 || !cfg.profile().neutral());
        if let Some(old) = &self.active
            && target.is_none_or(|s| s.id != old.id)
            && let Err(e) = self.restore()
        {
            self.requested = false;
            self.error = Some(e.to_string());
            config::log(&e.to_string());
            return;
        }
        if let Some(s) = target
            && let Err(e) = self.apply(s, cfg.profile())
        {
            self.requested = false;
            let msg = self.restore().err().unwrap_or(e).to_string();
            config::log(&msg);
            self.error = Some(msg);
        }
    }
}
impl Drop for Gamma {
    fn drop(&mut self) {
        if self.active.is_some() {
            self.reset();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn switching() -> (Change, config::Config) {
        let original = Curve((0..768).map(|i| ((i % 256) * 257) as u16).collect());
        let mut cfg = config::Config::default();
        cfg.choose_night(2);
        (
            Change {
                id: "test".into(),
                applied: original.adjusted(&cfg.profile()),
                previous: Some(original.adjust(140)),
                original,
                amount: cfg.gamma,
                tuning: cfg.night.tuning,
            },
            cfg,
        )
    }

    #[test]
    fn night_switch_recovers_either_ramp_and_reads_legacy_backup() {
        let (mut change, _) = switching();
        let old = change.previous.take().unwrap();
        let legacy = serde_json::to_string(&change).unwrap();
        assert!(!legacy.contains("previous") && !legacy.contains("tuning"));
        let decoded: Change = serde_json::from_str(&legacy).unwrap();
        assert_eq!(decoded.decision(&old), Restore::Conflict);
        change.previous = Some(old.clone());
        let saved: Change = serde_json::from_slice(&serde_json::to_vec(&change).unwrap()).unwrap();
        assert_eq!(saved.decision(&old), Restore::Undo);
        assert_eq!(saved.decision(&change.applied), Restore::Undo);
        assert_eq!(saved.decision(&change.original), Restore::Done);
        assert_eq!(
            saved.decision(&change.original.adjust(190)),
            Restore::Conflict
        );
    }

    #[test]
    #[ignore = "manual CPU timing, no display or driver access"]
    fn night_cost() {
        use std::{hint::black_box, time::Instant};
        let (change, cfg) = switching();
        let screen = Screen {
            id: change.id.clone(),
            label: String::new(),
            gdi: String::new(),
            advanced: false,
        };
        let start = Instant::now();
        for _ in 0..1_000_000 {
            black_box(black_box(&change).matches(black_box(&screen), black_box(&cfg)));
        }
        println!(
            "Same display and profile: {:.1} ns/check",
            start.elapsed().as_secs_f64() * 1000.
        );
        let mut profile = cfg.profile();
        for kind in ["Deep Night", "Edited"] {
            let start = Instant::now();
            for _ in 0..1000 {
                black_box(change.original.adjusted(black_box(&profile)));
            }
            println!(
                "{kind}: {:.1} us/ramp",
                start.elapsed().as_secs_f64() * 1000.
            );
            profile.set_point(0, 4, 50);
        }
    }
    #[test]
    fn rejects_damaged_recovery() {
        let applied = Curve((0..768).map(|i| ((i % 256) * 257) as u16).collect());
        for original in [Curve(vec![0; 768]), Curve(vec![1; 256])] {
            let saved = Change {
                id: "test".into(),
                original,
                applied: applied.clone(),
                amount: 140,
                tuning: Default::default(),
                previous: None,
            };
            assert_eq!(saved.decision(&applied), Restore::Conflict);
        }
    }
    #[test]
    fn preserves_calibration() {
        let c = Curve((0..768).map(|i| ((i % 256) * 257) as u16).collect());
        assert_eq!(c.adjust(100), c);
        let saved = Change {
            id: "test".into(),
            original: c.clone(),
            applied: c.adjust(150),
            amount: 150,
            tuning: Default::default(),
            previous: None,
        };
        assert!(saved.applied.0[100] > c.0[100]);
        assert_eq!(saved.applied.0[0], 0);
        assert_eq!(saved.decision(&c), Restore::Done);
        assert_eq!(saved.decision(&c.adjust(150)), Restore::Undo);
        assert_eq!(saved.decision(&c.adjust(200)), Restore::Conflict);
    }
}
