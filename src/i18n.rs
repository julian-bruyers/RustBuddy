use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};
include!(concat!(env!("OUT_DIR"), "/messages.rs"));

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Language {
    #[default]
    #[serde(rename = "en-GB")]
    English,
    #[serde(rename = "de-DE")]
    German,
    #[serde(rename = "zh-CN")]
    Chinese,
    #[serde(rename = "hi-IN")]
    Hindi,
    #[serde(rename = "es-ES")]
    Spanish,
    #[serde(rename = "fr-FR")]
    French,
    #[serde(rename = "ar-SA")]
    Arabic,
}

// Both Iced and the Win32 worker read immutable, embedded catalogs.
static CURRENT: AtomicU8 = AtomicU8::new(Language::English as u8);
impl Language {
    pub const ALL: [Self; 7] = [
        Self::English,
        Self::German,
        Self::Chinese,
        Self::Hindi,
        Self::Spanish,
        Self::French,
        Self::Arabic,
    ];
    pub fn activate(self) {
        CURRENT.store(self as u8, Ordering::Relaxed);
    }
    pub fn current() -> Self {
        Self::ALL[CURRENT.load(Ordering::Relaxed) as usize]
    }
    fn catalog(self) -> &'static Messages {
        match self {
            Self::English => &EN_GB,
            Self::German => &DE_DE,
            Self::Chinese => &ZH_CN,
            Self::Hindi => &HI_IN,
            Self::Spanish => &ES_ES,
            Self::French => &FR_FR,
            Self::Arabic => &AR_SA,
        }
    }
}
impl std::fmt::Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Chinese => "简体中文",
            Self::Hindi => "हिन्दी",
            Self::Spanish => "Español",
            Self::French => "Français",
            Self::Arabic => "العربية",
        })
    }
}
pub fn t() -> &'static Messages {
    Language::current().catalog()
}
pub fn rtl() -> bool {
    Language::current() == Language::Arabic
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_languages_roundtrip() {
        for (i, lang) in Language::ALL.into_iter().enumerate() {
            assert_eq!(i, lang as usize);
            let config = crate::config::Config {
                language: lang,
                ..Default::default()
            };
            let decoded: crate::config::Config =
                toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
            assert_eq!(decoded.language, lang);
            assert!(!lang.catalog().settings.is_empty());
            for (list, count) in [
                (lang.catalog().raid_items, crate::raid::catalog::N),
                (lang.catalog().raid_grades, 4),
                (lang.catalog().raid_objects, 34),
            ] {
                assert_eq!(list.split('|').count(), count);
                assert!(list.split('|').all(|s| !s.trim().is_empty()));
            }
        }
    }
}
