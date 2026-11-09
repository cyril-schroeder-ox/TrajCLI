//! Conservative spatial candidates; the caller retains the exact distance test.
//! Reciprocal-vector bounds make the periodic grid valid for tilted/rotated cells.
use crate::periodic::Cell;
use std::collections::HashMap;
pub(super) struct Neighbors {
    buckets: HashMap<[i64; 3], Vec<usize>>,
    bins: Option<[i64; 3]>,
    cutoff: f64,
}
impl Neighbors {
    pub fn new(points: impl Iterator<Item = [f64; 3]>, cutoff: f64, cell: Option<&Cell>) -> Self {
        let bins = cell.map(|c| {
            c.fractional_extents(cutoff)
                .map(|v| (1.0 / v.max(1e-12)).floor().clamp(1.0, 1e6) as i64)
        });
        let mut result = Self {
            buckets: HashMap::new(),
            bins,
            cutoff: cutoff.max(1e-12),
        };
        for (i, point) in points.enumerate() {
            result
                .buckets
                .entry(result.key(point, cell))
                .or_default()
                .push(i);
        }
        result
    }
    fn key(&self, point: [f64; 3], cell: Option<&Cell>) -> [i64; 3] {
        if let (Some(bins), Some(cell)) = (self.bins, cell) {
            let f = cell.fractional(point);
            std::array::from_fn(|i| {
                ((f[i].rem_euclid(1.0) * bins[i] as f64).floor() as i64).rem_euclid(bins[i])
            })
        } else {
            point.map(|v| (v / self.cutoff).floor() as i64)
        }
    }
    pub fn visit(&self, point: [f64; 3], cell: Option<&Cell>, mut visit: impl FnMut(usize)) {
        let key = self.key(point, cell);
        // Width is at least the cutoff extent in each reciprocal direction.
        // Deduplicate wrapped neighbors for axes with one or two bins.
        let keys: [Vec<i64>; 3] = std::array::from_fn(|i| {
            let mut values: Vec<_> = (-1..=1)
                .map(|d| {
                    self.bins.map_or(key[i].saturating_add(d), |b| {
                        (key[i].saturating_add(d)).rem_euclid(b[i])
                    })
                })
                .collect();
            values.sort_unstable();
            values.dedup();
            values
        });
        for &x in &keys[0] {
            for &y in &keys[1] {
                for &z in &keys[2] {
                    if let Some(indices) = self.buckets.get(&[x, y, z]) {
                        for &i in indices {
                            visit(i);
                        }
                    }
                }
            }
        }
    }
}
