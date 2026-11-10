//! Opt-in developer diagnostics; none of this module enters the shipped binary.
//!
//! Replicate the bundled public ubiquitin structure in a 3D lattice. The same
//! camera sequence and molecular detail are used for every thread count. These
//! measurements stop at ANSI encoding: SSH transport, terminal paint, trajectory
//! decoding and periodic reconstruction are deliberately measured elsewhere.
use crate::{
    app::VizMode,
    model::protein::Protein,
    parser::pdb,
    render::{
        camera::Camera,
        color::{ColorScheme, ColorSchemeType},
        framebuffer::{Framebuffer, framebuffer_to_braille_widget},
        hd, ribbon,
    },
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    buffer::Buffer,
    layout::Rect,
    widgets::Widget,
};
use rayon::{ThreadPool, ThreadPoolBuilder};
use serde::Serialize;
use std::{hint::black_box, path::PathBuf, time::Instant};

fn numbers(name: &str, default: &str, maximum: usize) -> Vec<usize> {
    let values: Vec<_> = std::env::var(name)
        .unwrap_or_else(|_| default.into())
        .split(',')
        .map(|v| v.trim().parse::<usize>().expect("integer benchmark option"))
        .collect();
    assert!(!values.is_empty());
    assert!(values.iter().all(|v| (1..=maximum).contains(v)));
    values
}

/// Construct different-sized assemblies without joining unrelated molecules.
fn assembly(template: &Protein, copies: usize) -> Protein {
    let side = (copies as f64).cbrt().ceil() as usize;
    let spacing = template.bounding_radius() * 2.2;
    let mut protein = Protein {
        name: "synthetic ubiquitin lattice".into(),
        chains: Vec::with_capacity(copies * template.chains.len()),
        ligands: vec![],
    };
    for copy in 0..copies {
        let offset =
            [copy % side, (copy / side) % side, copy / (side * side)].map(|v| v as f64 * spacing);
        for original in &template.chains {
            let mut chain = original.clone();
            chain.id = format!("{}-{copy}", original.id);
            for atom in chain.residues.iter_mut().flat_map(|r| &mut r.atoms) {
                atom.x += offset[0];
                atom.y += offset[1];
                atom.z += offset[2];
            }
            protein.chains.push(chain);
        }
    }
    protein.center();
    protein
}

#[derive(Default, Serialize)]
struct Samples {
    raster_ms: Vec<f64>,
    text_and_ansi_ms: Vec<f64>,
    total_ms: Vec<f64>,
    ansi_bytes: Vec<usize>,
    // Untimed output-equivalence guard, not a performance measurement.
    #[serde(skip)]
    signatures: Vec<u64>,
}

fn percentile(values: &[f64], fraction: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[((sorted.len() - 1) as f64 * fraction).round() as usize]
}

/// Use a stable checksum of the actual raster, outside the timed interval.
fn signature(fb: &Framebuffer) -> u64 {
    fb.color.iter().flatten().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

#[allow(clippy::too_many_arguments)]
fn measure(
    protein: &Protein,
    colors: &ColorScheme,
    camera: &Camera,
    mode: VizMode,
    area: Rect,
    mesh: &[ribbon::RibbonTriangle],
    pool: &ThreadPool,
    count: usize,
) -> Samples {
    let mut camera = camera.clone();
    let mut fb = Framebuffer::new(1, 1);
    let mut previous = Buffer::empty(area);
    let mut current = Buffer::empty(area);
    let mut bytes = Vec::new();
    let mut samples = Samples::default();
    // Repeat identical warm-up/measured rotations for every candidate. Paused
    // viewport caching must not turn this into a benchmark of cache hits.
    for sample in 0..count + 3 {
        camera.rot_x = 0.2 + sample as f64 * 0.017;
        camera.rot_y = 0.4 + sample as f64 * 0.023;
        let begin = Instant::now();
        pool.install(|| {
            hd::render_hd_framebuffer_into(
                &mut fb,
                protein,
                &camera,
                colors,
                mode,
                f64::from(area.width) * 2.0,
                f64::from(area.height) * 4.0,
                mesh,
                false,
                &[],
                hd::RenderOptions::default(),
            );
        });
        let raster_ms = begin.elapsed().as_secs_f64() * 1000.0;
        let encode_begin = Instant::now();
        current.reset();
        let mut widget = framebuffer_to_braille_widget(&fb, (2.0 / camera.zoom) as f32);
        widget.truecolor = false;
        widget.render(area, &mut current);
        bytes.clear();
        {
            let mut backend = CrosstermBackend::new(&mut bytes);
            backend.draw(previous.diff(&current).into_iter()).unwrap();
            backend.flush().unwrap();
        }
        let encode_ms = encode_begin.elapsed().as_secs_f64() * 1000.0;
        let total_ms = begin.elapsed().as_secs_f64() * 1000.0;
        if sample >= 3 {
            samples.raster_ms.push(raster_ms);
            samples.text_and_ansi_ms.push(encode_ms);
            samples.total_ms.push(total_ms);
            samples.ansi_bytes.push(bytes.len());
            samples.signatures.push(signature(&fb));
        }
        black_box(&bytes);
        std::mem::swap(&mut previous, &mut current);
    }
    samples
}

#[test]
#[ignore = "opt-in release synthetic scaling benchmark; never runs at viewer startup"]
fn benchmark_synthetic_scaling() {
    if cfg!(debug_assertions) {
        panic!("Use cargo test --release");
    }
    let copies = numbers("PV_BENCH_COPIES", "2,16,160", 2000);
    let candidates = numbers("PV_BENCH_THREADS", "1,2,4,8", 256);
    let count = numbers("PV_BENCH_SAMPLES", "13", 1000)[0];
    assert!(count >= 5, "At least five samples are required");
    let available = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1);
    let allocated = std::env::var("SLURM_CPUS_PER_TASK")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(available);
    let budget = available.min(allocated).max(1);
    let mut threads: Vec<_> = candidates.into_iter().filter(|&n| n <= budget).collect();
    threads.push(1);
    threads.sort_unstable();
    threads.dedup();
    let pools: Vec<_> = threads
        .iter()
        .map(|&n| ThreadPoolBuilder::new().num_threads(n).build().unwrap())
        .collect();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/1UBQ.pdb");
    let mut template = pdb::load_structure(path.to_str().unwrap()).unwrap();
    template.ligands.clear();
    template.center();
    let mut cases = vec![];
    for copies in copies {
        let protein = assembly(&template, copies);
        let colors = ColorScheme::new(ColorSchemeType::Chain, protein.residue_count());
        for (width, height) in [(120, 36), (240, 72)] {
            let area = Rect::new(0, 0, width, height);
            let mut camera = Camera::default();
            camera.zoom =
                0.85 * f64::from(width.min(height * 2)) / protein.bounding_radius().max(1.0);
            camera.distance = protein.bounding_radius() * 3.0;
            for mode in [VizMode::Cartoon, VizMode::Backbone, VizMode::Wireframe] {
                let mut mesh = vec![];
                let mesh_begin = Instant::now();
                if mode == VizMode::Cartoon {
                    ribbon::generate_ribbon_mesh_with_lod(
                        &protein,
                        &colors,
                        ribbon::RibbonLod::for_text(camera.zoom),
                        &mut mesh,
                    );
                }
                let mesh_build_ms = mesh_begin.elapsed().as_secs_f64() * 1000.0;
                let mut reference: Option<(Vec<u64>, Vec<usize>)> = None;
                // Interleave one-sample rounds across candidates rather than
                // measuring each complete candidate in a long contiguous run.
                // Each round includes its own warmup and identical rotations.
                let mut measurements: Vec<_> = threads.iter().map(|_| Samples::default()).collect();
                for round in 0..3 {
                    for offset in 0..threads.len() {
                        let index = (offset + round) % threads.len();
                        let batch = measure(
                            &protein,
                            &colors,
                            &camera,
                            mode,
                            area,
                            &mesh,
                            &pools[index],
                            count,
                        );
                        if let Some((signatures, bytes)) = &reference {
                            assert_eq!(
                                &batch.signatures, signatures,
                                "Raster depends on thread count"
                            );
                            assert_eq!(
                                &batch.ansi_bytes, bytes,
                                "ANSI output depends on thread count"
                            );
                        } else {
                            reference = Some((batch.signatures.clone(), batch.ansi_bytes.clone()));
                        }
                        let samples = &mut measurements[index];
                        samples.raster_ms.extend(batch.raster_ms);
                        samples.text_and_ansi_ms.extend(batch.text_and_ansi_ms);
                        samples.total_ms.extend(batch.total_ms);
                        samples.ansi_bytes.extend(batch.ansi_bytes);
                    }
                }
                for (&threads, samples) in threads.iter().zip(measurements) {
                    let median = percentile(&samples.total_ms, 0.5);
                    eprintln!(
                        "synthetic atoms={} cells={width}x{height} mode={mode:?} threads={threads} median={median:.3}ms",
                        protein.atom_count()
                    );
                    cases.push(serde_json::json!({
                        "copies":copies, "atoms":protein.atom_count(), "residues":protein.residue_count(),
                        "cells":[width,height], "mode":format!("{mode:?}"), "threads":threads,
                        "triangles":mesh.len(), "mesh_build_ms":mesh_build_ms,
                        "median_ms":median, "p95_ms":percentile(&samples.total_ms,0.95),
                        "median_raster_ms":percentile(&samples.raster_ms,0.5),
                        "median_text_ansi_ms":percentile(&samples.text_and_ansi_ms,0.5),
                        "samples":samples,
                    }));
                }
            }
        }
    }
    let result = serde_json::json!({
        "scope":"synthetic rotating-view CPU scaling; excludes trajectory decoding, PBC, SSH transport and terminal paint",
        "fixture":"3D lattice of bundled public 1UBQ polymer copies; fixed quality across thread counts",
        "os":std::env::consts::OS, "architecture":std::env::consts::ARCH,
        "cpu_budget":budget, "threads":threads, "repeats":3, "samples_per_repeat":count,
        "output_equivalent":true, "cases":cases,
    });
    if let Some(path) = std::env::var_os("PV_BENCH_OUTPUT") {
        std::fs::write(path, serde_json::to_vec_pretty(&result).unwrap()).unwrap();
    }
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
}
