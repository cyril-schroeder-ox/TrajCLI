//! Explicit component profile; no terminal or trajectory coordinates exported.
use crate::{
    app::VizMode,
    render::{
        camera::Camera,
        color::{ColorScheme, ColorSchemeType},
        framebuffer::{Framebuffer, framebuffer_to_braille_widget},
        hd, ribbon,
    },
    trajectory,
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    buffer::Buffer,
    layout::Rect,
    widgets::Widget,
};
use std::{collections::BTreeMap, time::Instant};

#[test]
#[ignore = "real trajectory CPU component profile; requires explicit input paths"]
fn benchmark_real_pipeline() {
    let topology = std::env::var("PV_BENCH_TOPOLOGY").expect("PV_BENCH_TOPOLOGY");
    let xtc = std::env::var("PV_BENCH_XTC").expect("PV_BENCH_XTC");
    let python = std::env::var("PV_BENCH_PYTHON").unwrap_or("python3".into());
    let samples = std::env::var("PV_BENCH_FRAMES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(24usize);
    rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build_global()
        .ok();
    let mut cases = vec![];
    for (mode, stride) in [
        (VizMode::Backbone, 1),
        (VizMode::Cartoon, 1),
        (VizMode::Cartoon, 10),
    ] {
        let args = vec![topology.clone(), xtc.clone()];
        let (mut reader, mut protein) =
            trajectory::Trajectory::open(&python, &args, 10, 0, false).unwrap();
        let colors = ColorScheme::new(ColorSchemeType::Chain, protein.residue_count());
        let mut camera = Camera::default();
        camera.zoom = 0.9 * 144.0 / (2.0 * protein.bounding_radius().max(1.0));
        camera.distance = (protein.bounding_radius() * 3.0).max(10.0);
        let mut mesh = vec![];
        let mut fb = Framebuffer::new(1, 1);
        let area = Rect::new(0, 0, 180, 36);
        let mut previous = Buffer::empty(area);
        let mut current = Buffer::empty(area);
        let mut bytes = Vec::new();
        let mut timings: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        let mut total_bytes = 0;
        let mut changed_cells = 0;
        for sample in 1..=samples {
            let start = Instant::now();
            let frame = reader
                .read_at_for_profile((sample * stride).min(reader.topology.frames - 1))
                .unwrap();
            timings
                .entry("read_decode_reconstruct_pipe")
                .or_default()
                .push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            trajectory::apply_coordinates(&mut protein, &reader.mapping, &frame).unwrap();
            reader.recycle_positions(frame.positions);
            timings
                .entry("apply_coordinates")
                .or_default()
                .push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            if mode == VizMode::Cartoon {
                trajectory::update_secondary(&mut protein);
            }
            timings
                .entry("secondary_structure")
                .or_default()
                .push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            if mode == VizMode::Cartoon {
                if std::env::var("PV_BENCH_DETAIL").as_deref() == Ok("full") {
                    ribbon::generate_ribbon_mesh_into(&protein, &colors, &mut mesh);
                } else {
                    ribbon::generate_ribbon_mesh_with_lod(
                        &protein,
                        &colors,
                        ribbon::RibbonLod::for_text(camera.zoom),
                        &mut mesh,
                    );
                }
            }
            timings
                .entry("ribbon_mesh")
                .or_default()
                .push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            hd::render_hd_framebuffer_into(
                &mut fb,
                &protein,
                &camera,
                &colors,
                mode,
                360.0,
                144.0,
                &mesh,
                true,
                &[],
                Default::default(),
            );
            timings
                .entry("raster")
                .or_default()
                .push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            let mut widget = framebuffer_to_braille_widget(&fb, (2.0 / camera.zoom) as f32);
            widget.truecolor = false;
            widget.render(area, &mut current);
            timings
                .entry("text_cells")
                .or_default()
                .push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            let changes = previous.diff(&current);
            changed_cells += changes.len();
            bytes.clear();
            {
                let mut backend = CrosstermBackend::new(&mut bytes);
                backend.draw(changes.into_iter()).unwrap();
                backend.flush().unwrap();
            }
            total_bytes += bytes.len();
            std::mem::swap(&mut previous, &mut current);
            timings
                .entry("diff_ansi_encode")
                .or_default()
                .push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            std::hint::black_box(reader.status());
            timings
                .entry("status_format")
                .or_default()
                .push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let stage_means: BTreeMap<_, _> = timings
            .iter()
            .map(|(stage, times)| (*stage, times.iter().sum::<f64>() / times.len() as f64))
            .collect();
        cases.push(serde_json::json!({"mode":format!("{mode:?}"),"stride":stride,"frames":samples,
            "triangles":mesh.len(),"mean_ms":stage_means,"mean_bytes":total_bytes as f64/samples as f64,
            "mean_changed_cells":changed_cells as f64/samples as f64}));
    }
    let result = serde_json::json!({"scope":"real-data component profile; no SSH write or macOS terminal paint included","cases":cases});
    if let Ok(path) = std::env::var("PV_BENCH_OUTPUT") {
        std::fs::write(path, serde_json::to_vec_pretty(&result).unwrap()).unwrap();
    }
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
}
