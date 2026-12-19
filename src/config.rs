use crate::art;
use crate::i18n::t;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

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
