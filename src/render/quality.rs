//! Mesh detail is independent of output pixel dimensions.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    clap::ValueEnum,
)]
pub enum Quality {
    #[default]
    Low,
    Medium,
    High,
}
impl Quality {
    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
    pub fn scale(self) -> usize {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 4,
        }
    }
    pub fn triangle_budget(self) -> usize {
        super::mesh::SCENE_TRIANGLES * self.scale()
    }
    pub fn sphere_triangles(self) -> usize {
        let s = self.scale();
        2 * (8 * s) * (6 * s - 1)
    }
}
