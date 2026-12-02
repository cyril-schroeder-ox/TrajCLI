//! Explicitly calculated residue data, retained with its analysis context.
use super::color::ColorSchemeType;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scalar {
    pub kind: ColorSchemeType,
    pub label: String,
    pub units: String,
    pub low: f64,
    pub high: f64,
    pub values: BTreeMap<String, BTreeMap<i32, BTreeMap<String, f64>>>,
    pub details: serde_json::Value,
    #[serde(skip)]
    bytes: std::sync::OnceLock<usize>,
}
impl Scalar {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(self.kind, ColorSchemeType::Sasa | ColorSchemeType::Rmsf)
                && self.label.len() <= 256
                && self.units.len() <= 32
                && self.low.is_finite()
                && self.high.is_finite()
                && self.high > self.low,
            "Invalid calculated property"
        );
        let mut count = 0;
        for (chain, residues) in &self.values {
            anyhow::ensure!(chain.len() <= 256, "Invalid property chain");
            for codes in residues.values() {
                for (code, value) in codes {
                    count += 1;
                    anyhow::ensure!(
                        code.len() <= 32 && value.is_finite() && *value >= 0.0,
                        "Invalid residue property"
                    );
                }
            }
        }
        anyhow::ensure!(
            count > 0 && count <= 1_000_000,
            "Property must contain 1..1000000 residues"
        );
        Ok(())
    }
    pub fn value(&self, chain: &str, resid: i32, code: Option<&str>) -> Option<f64> {
        self.values
            .get(chain)?
            .get(&resid)?
            .get(code.unwrap_or(""))
            .copied()
    }
    pub fn bytes(&self) -> usize {
        *self.bytes.get_or_init(|| {
            self.values
                .iter()
                .map(|(c, r)| {
                    c.len()
                        + r.values()
                            .map(|codes| 64 + codes.keys().map(|k| 64 + k.len()).sum::<usize>())
                            .sum::<usize>()
                })
                .sum::<usize>()
                + self.details.to_string().len()
                + 512
        })
    }
}
