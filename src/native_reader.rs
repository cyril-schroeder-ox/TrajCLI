//! Optional NumPy/ctypes kernel; exact pointer-doubling arithmetic without gathers.
//! This library has no Python ABI dependency. Standalone readers retain NumPy.
/// Sum a validated forest using the same addition order as NumPy.
///
/// # Safety
/// Pointers must identify aligned, live contiguous buffers: `3*n` doubles in
/// vectors/raw, `n` roots, `3*n` floats in output, and `levels` pointers to `n`
/// indices. Output and vectors must be uniquely writable and disjoint from one
/// another and all inputs. The caller retains every buffer until return.
/// Indices are checked before writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pv_forest_sum_v1(
    n: usize,
    levels: usize,
    vectors: *mut f64,
    ancestors: *const *const usize,
    raw: *const f64,
    roots: *const usize,
    output: *mut f32,
) -> i32 {
    if n == 0
        || n > 10_000_000
        || levels > 64
        || vectors.is_null()
        || ancestors.is_null()
        || raw.is_null()
        || roots.is_null()
        || output.is_null()
    {
        return -1;
    }
    let parents = unsafe { std::slice::from_raw_parts(ancestors, levels) };
    for &p in parents {
        if p.is_null()
            || unsafe { std::slice::from_raw_parts(p, n) }
                .iter()
                .any(|&i| i >= n)
        {
            return -2;
        }
    }
    let roots = unsafe { std::slice::from_raw_parts(roots, n) };
    if roots.iter().any(|&i| i >= n) {
        return -2;
    }
    let raw = unsafe { std::slice::from_raw_parts(raw, n * 3) };
    let output = unsafe { std::slice::from_raw_parts_mut(output, n * 3) };
    let mut scratch = Vec::new();
    if scratch.try_reserve_exact(n * 3).is_err() {
        return -3;
    }
    scratch.resize(n * 3, 0.);
    let mut current = unsafe { std::slice::from_raw_parts_mut(vectors, n * 3) };
    let mut next = scratch.as_mut_slice();
    for &p in parents {
        let p = unsafe { std::slice::from_raw_parts(p, n) };
        for i in 0..n {
            for axis in 0..3 {
                next[i * 3 + axis] = current[i * 3 + axis] + current[p[i] * 3 + axis];
            }
        }
        std::mem::swap(&mut current, &mut next);
    }
    for i in 0..n {
        for axis in 0..3 {
            output[i * 3 + axis] = (current[i * 3 + axis] + raw[roots[i] * 3 + axis]) as f32;
        }
    }
    0
}
