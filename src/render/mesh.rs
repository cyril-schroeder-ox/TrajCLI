//! Borrowed geometry batches avoid cloning cached surfaces into a combined mesh.
use super::ribbon::RibbonTriangle;
/// Scene-wide triangle budget, including every visible representation.
/// At most about 512 MiB for geometry, projected triangles and builder capacity;
/// viewport buffers, input topology and surface-grid scratch are additional.
pub const SCENE_TRIANGLES: usize = 500_000;
#[derive(Clone, Copy)]
pub struct MeshView<'a> {
    pub batches: [&'a [RibbonTriangle]; 3],
}
impl<'a> MeshView<'a> {
    pub fn iter(self) -> impl Iterator<Item = &'a RibbonTriangle> {
        self.batches.into_iter().flatten()
    }
    pub fn len(self) -> usize {
        self.batches.iter().map(|b| b.len()).sum()
    }
    pub fn is_empty(self) -> bool {
        self.batches.iter().all(|b| b.is_empty())
    }
}
impl<'a> From<&'a [RibbonTriangle]> for MeshView<'a> {
    fn from(value: &'a [RibbonTriangle]) -> Self {
        Self {
            batches: [value, &[], &[]],
        }
    }
}
impl<'a> From<&'a Vec<RibbonTriangle>> for MeshView<'a> {
    fn from(value: &'a Vec<RibbonTriangle>) -> Self {
        Self::from(value.as_slice())
    }
}
impl<'a, const N: usize> From<&'a [RibbonTriangle; N]> for MeshView<'a> {
    fn from(value: &'a [RibbonTriangle; N]) -> Self {
        Self::from(value.as_slice())
    }
}
