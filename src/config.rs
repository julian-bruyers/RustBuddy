use crate::art;
use crate::i18n::t;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn root() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("RustBuddy")
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn log(msg: &str) {
    use std::io::Write;
    let path = root().join("rustbuddy.log");
    if fs::metadata(&path).is_ok_and(|f| f.len() > 512 * 1024) {
        let _ = fs::rename(&path, path.with_extension("old"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {msg}", now());
    }
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let mut f = fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path).context(t().replace_failed)
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Sight {
    pub shape: usize,
    pub svg: Option<Arc<str>>,
    pub size: u16,
    pub stroke: u16,
    pub alpha: u8,
    pub color: String,
    pub original: bool,
    pub outline: u16,
    pub border: String,
}
impl Default for Sight {
    fn default() -> Self {
        Self {
            shape: 5,
            svg: None,
            size: 32,
            stroke: 100,
            alpha: 100,
            color: "BAFA5C".into(),
            original: false,
            outline: 1,
            border: "151817".into(),
        }
    }
}
impl Sight {
    pub fn source(&self) -> &str {
        self.svg.as_deref().unwrap_or(art::FORMS[self.shape])
    }
    pub fn valid(&self) -> Result<()> {
        ensure!(
            self.shape < art::FORMS.len()
                && (2..=256).contains(&self.size)
                && (10..=400).contains(&self.stroke)
                && self.alpha <= 100
                && self.outline <= 6,
            t().bad_size
        );
        art::rgb(&self.color)?;
        art::rgb(&self.border)?;
        if let Some(svg) = &self.svg {
            art::validate(svg)?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Preset {
    pub name: String,
    pub sight: Sight,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub language: crate::i18n::Language,
    pub current: Sight,
    pub presets: Arc<Vec<Preset>>,
    pub selected: Option<usize>,
    pub enabled: bool,
    pub auto_hide: bool,
    pub gamma: u16,
    pub notifications: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            language: Default::default(),
            current: Sight::default(),
            presets: Arc::default(),
            selected: None,
            enabled: true,
            auto_hide: true,
            gamma: 140,
            notifications: true,
        }
    }
}
impl Config {
    pub fn path() -> PathBuf {
        root().join("config.toml")
    }
    pub fn load(path: &Path) -> Result<Self> {
        ensure!(
            fs::metadata(path)?.len() <= 12 * 1024 * 1024,
            t().large_config
        );
        Self::parse(&fs::read_to_string(path)?)
    }
    fn parse(source: &str) -> Result<Self> {
        let c: Self = toml::from_str(source).context(t().invalid_config)?;
        c.validate()?;
        Ok(c)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (100..=250).contains(&self.gamma)
                && self.presets.len() <= 64
                && self.selected.is_none_or(|i| i < self.presets.len()),
            t().invalid_config
        );
        self.current.valid()?;
        for (i, p) in self.presets.iter().enumerate() {
            self.check_name(&p.name, Some(i))?;
            p.sight.valid()?;
        }
        Ok(())
    }
    fn check_name(&self, name: &str, except: Option<usize>) -> Result<()> {
        ensure!(
            !name.trim().is_empty()
                && name.chars().count() <= 40
                && !name.contains(['&', '\n', '\r', '\t']),
            t().name_rule
        );
        ensure!(
            !self
                .presets
                .iter()
                .enumerate()
                .any(|(i, p)| Some(i) != except && p.name.to_lowercase() == name.to_lowercase()),
            t().duplicate
        );
        Ok(())
    }
    pub fn write(&self, path: &Path) -> Result<()> {
        let data = toml::to_string_pretty(self)?;
        ensure!(data.len() <= 12 * 1024 * 1024, t().large_config);
        atomic_write(path, data.as_bytes())
    }
    pub fn choose(&mut self, i: usize) {
        if let Some(p) = self.presets.get(i) {
            self.current = p.sight.clone();
            self.selected = Some(i);
        }
    }
    pub fn cycle(&mut self, back: bool) {
        let n = self.presets.len();
        if n == 0 {
            return;
        }
        let pos = match (self.selected, back) {
            (Some(i), true) => (i + n - 1) % n,
            (Some(i), false) => (i + 1) % n,
            (None, true) => n - 1,
            _ => 0,
        };
        self.choose(pos)
    }
    pub fn save_as(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        self.check_name(name, None)?;
        ensure!(self.presets.len() < 64, t().too_many);
        Arc::make_mut(&mut self.presets).push(Preset {
            name: name.into(),
            sight: self.current.clone(),
        });
        self.selected = Some(self.presets.len() - 1);
        Ok(())
    }
    pub fn save(&mut self) -> Result<()> {
        let i = self.selected.context(t().save_first)?;
        Arc::make_mut(&mut self.presets)[i].sight = self.current.clone();
        Ok(())
    }
    pub fn rename(&mut self, name: &str) -> Result<()> {
        let i = self.selected.context(t().select_first)?;
        self.check_name(name.trim(), Some(i))?;
        Arc::make_mut(&mut self.presets)[i].name = name.trim().into();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_draft() -> Result<()> {
        let mut c = Config::default();
        c.save_as("green")?;
        c.current.color = "FF0000".into();
        let mut c: Config = toml::from_str(&toml::to_string(&c)?)?;
        assert_ne!(c.current, c.presets[0].sight);
        c.save_as("red")?;
        c.cycle(true);
        assert_eq!(c.current.color, "BAFA5C");
        c.current.size = 70;
        c.save()?;
        assert_eq!(c.presets[0].sight.size, 70);
        assert!(c.save_as("Green").is_err());
        Ok(())
    }
    #[test]
    fn legacy_settings_keep_their_values_and_get_english() -> Result<()> {
        let old = Config::parse(
            "repository = ''\ngamma = 165\n[[presets]]\nname = 'Night'\n[presets.sight]\nsize = 44",
        )?;
        assert_eq!(old.language, crate::i18n::Language::English);
        assert_eq!(old.gamma, 165);
        assert_eq!(old.presets[0].sight.size, 44);
        let custom = Config::parse("repository = 'owner/other'\nlanguage = 'ar-SA'")?;
        assert!(!toml::to_string(&custom)?.contains("repository"));
        assert_eq!(custom.language, crate::i18n::Language::Arabic);
        Ok(())
    }
    #[test]
    fn embedded_svg_survives_transfer() -> Result<()> {
        let mut c = Config::default();
        c.current.svg = Some(art::FORMS[1].into());
        c.save_as("Custom")?;
        let config: Config = toml::from_str(&toml::to_string_pretty(&c)?)?;
        config.validate()?;
        assert_eq!(config.current, config.presets[0].sight);
        assert_eq!(config.current.svg, c.current.svg);
        Ok(())
    }
}
