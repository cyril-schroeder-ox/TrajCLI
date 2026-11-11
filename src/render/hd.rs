use super::mesh::MeshView;
use crate::app::VizMode;
use crate::model::interface::{Interaction, InteractionType};
use crate::model::protein::{LigandType, MoleculeType, Protein};
use crate::render::bond::atoms_bonded;
use crate::render::camera::Camera;
use crate::render::color::{ColorScheme, color_to_rgb};
use crate::render::framebuffer::Framebuffer;
#[cfg(test)]
use crate::render::framebuffer::default_light_dir;
#[cfg(test)]
use crate::render::ribbon::RibbonTriangle;
use rayon::prelude::*;

/// Visual-only atom/bond controls; topology and periodic analysis stay intact.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct RenderOptions {
    #[serde(default)]
    pub nucleotide_style: super::nucleotides::Style,
    #[serde(default)]
    pub quality: super::quality::Quality,
    #[serde(default)]
    pub periodic_images: crate::periodic_images::Images,
    pub hydrogens: bool,
    pub bond_scale: f64,
    pub materials: crate::materials::Materials,
    pub helix_width: f64,
    pub sheet_width: f64,
    pub surface_spacing: f64,
    #[serde(default = "crate::materials::default_scale")]
    pub ion_radius_scale: f64,
    #[serde(default = "crate::materials::default_scale")]
    pub ligand_radius_scale: f64,
    #[serde(default = "crate::materials::default_scale")]
    pub tube_radius_scale: f64,
    #[serde(default)]
    pub silhouette: super::silhouette::Silhouette,
    #[serde(default)]
    pub flat_colours: bool,
    #[serde(default = "crate::materials::default_scale")]
    pub brightness: f64,
    #[serde(default)]
    pub axes: crate::render::axes::Axes,
    pub dither: bool,
    pub base_visible: bool,
    pub high_quality: bool,
}
impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            nucleotide_style: Default::default(),
            quality: Default::default(),
            periodic_images: Default::default(),
            hydrogens: false,
            bond_scale: 0.8,
            materials: Default::default(),
            helix_width: 1.0,
            sheet_width: 1.0,
            surface_spacing: 2.0,
            ion_radius_scale: 1.0,
            ligand_radius_scale: 1.0,
            tube_radius_scale: 1.0,
            silhouette: Default::default(),
            flat_colours: false,
            brightness: 1.0,
            axes: Default::default(),
            dither: false,
            base_visible: true,
            high_quality: false,
        }
    }
}
fn visible(element: &str, options: RenderOptions) -> bool {
    let element = element.trim();
    options.hydrogens
        || !(element.eq_ignore_ascii_case("H")
            || element.eq_ignore_ascii_case("D")
            || element.eq_ignore_ascii_case("T"))
}

/// Render the protein into a raw [`Framebuffer`] at the given pixel dimensions.
///
/// This is the core rasterization entry-point.  Callers decide how to present
/// the result -- either via braille characters or via a graphics-protocol
/// image (Sixel / Kitty) through ratatui-image.
#[allow(clippy::too_many_arguments)]
pub fn render_hd_framebuffer<'a>(
    protein: &Protein,
    camera: &Camera,
    color_scheme: &ColorScheme,
    viz_mode: VizMode,
    width: f64,
    height: f64,
    mesh: impl Into<MeshView<'a>>,
    show_ligands: bool,
    interactions: &[Interaction],
    options: RenderOptions,
) -> Framebuffer {
    let mesh = mesh.into();
    let px_w = width as usize;
    let px_h = height as usize;
    if px_w == 0 || px_h == 0 {
        return Framebuffer::new(1, 1);
    }

    let mut fb = Framebuffer::new(1, 1);
    render_hd_framebuffer_into(
        &mut fb,
        protein,
        camera,
        color_scheme,
        viz_mode,
        width,
        height,
        mesh,
        show_ligands,
        interactions,
        options,
    );
    fb
}

/// Rasterize into reusable storage instead of allocating two pixel arrays per frame.
#[allow(clippy::too_many_arguments)]
pub fn render_hd_framebuffer_into<'a>(
    fb: &mut Framebuffer,
    protein: &Protein,
    camera: &Camera,
    color_scheme: &ColorScheme,
    viz_mode: VizMode,
    width: f64,
    height: f64,
    mesh: impl Into<MeshView<'a>>,
    show_ligands: bool,
    interactions: &[Interaction],
    options: RenderOptions,
) {
    let mesh = mesh.into();
    let options = RenderOptions {
        dither: options.dither && !options.flat_colours,
        ..options
    };
    let px_w = width as usize;
    let px_h = height as usize;
    fb.resize_and_clear(px_w, px_h);
    fb.dither = options.dither;
    fb.enable_geometry_depth(options.silhouette.enabled && options.dither);
    let glow_enabled = color_scheme.group_glow()
        || (0..4).any(|i| options.materials.get(i).glow > 0.)
        || mesh
            .iter()
            .any(|t| t.material.as_ref().is_some_and(|m| m.glow > 0.));
    fb.enable_glow(glow_enabled);
    fb.drawing_glow = (options.materials.protein.glow * 255.).round() as u8;

    if px_w == 0 || px_h == 0 {
        return;
    }
    let half_w = px_w as f64 / 2.0;
    let half_h = px_h as f64 / 2.0;

    // Scale line thickness and circle radii relative to framebuffer size.
    // Values were tuned at ~160px wide (braille resolution) where 1.5px
    // lines and circles look correct.  At FullHD (~640px+) we scale up
    // proportionally.  Floor of 1.0 preserves the original look at low
    // resolutions; ceiling of 3.0 caps growth on 4K terminals.
    let ts = (px_w as f64 / 500.0).clamp(1.0, 3.0);

    let offsets = options.periodic_images.offsets();
    let include_base = options.base_visible && viz_mode.uses_mesh();
    for offset in offsets.clone() {
        // Pre-compute sin/cos once for the entire frame instead of per-vertex.
        let mut instance_camera = camera.clone();
        for (i, value) in offset.iter().enumerate() {
            instance_camera.target[i] -= value;
        }
        let cache = instance_camera.projection_cache();

        if options.base_visible {
            match viz_mode {
                VizMode::Cartoon | VizMode::Surface | VizMode::Tube | VizMode::VmdCartoon => {}
                VizMode::Backbone => {
                    render_backbone_fb(fb, protein, &cache, color_scheme, half_w, half_h, ts)
                }
                VizMode::Wireframe => render_wireframe_fb(
                    fb,
                    protein,
                    &cache,
                    color_scheme,
                    [half_w, half_h],
                    ts,
                    options,
                ),
            }
        }
        let ctx = TiledRenderCtx {
            half_w,
            half_h,
            px_w,
            px_h,
            materials: options.materials,
            transparent: false,
            dither: options.dither,
            include_base,
            flat_colours: options.flat_colours,
        };
        render_cartoon_tiled(fb, mesh, &cache, &ctx);
        fb.drawing_glow = 0;

        if show_ligands && options.base_visible && viz_mode != VizMode::Surface {
            render_ligands_fb(
                fb,
                protein,
                &cache,
                color_scheme,
                [half_w, half_h],
                MoleculePass {
                    thickness: ts,
                    transparent: false,
                },
                options,
            );
        }
    }
    let translucent = |a: f64| a > 0.0 && a < 1.0;
    let has_transparency = mesh.iter().any(|tri| {
        if tri.material.is_none() && !include_base {
            return false;
        }
        let m = tri.material.as_deref().copied().unwrap_or(if tri.surface {
            options.materials.surface
        } else {
            options.materials.protein
        });
        translucent(m.opacity)
    }) || (show_ligands
        && options.base_visible
        && (translucent(options.materials.ions.opacity)
            || translucent(options.materials.ligands.opacity)
            || protein.ligands.iter().flat_map(|l| &l.atoms).any(|a| {
                color_scheme
                    .group_material([a.x, a.y, a.z])
                    .is_some_and(|m| translucent(m.opacity))
            })));
    if has_transparency {
        if !options.dither {
            fb.begin_transparency();
        }
        for offset in offsets.clone() {
            let mut instance_camera = camera.clone();
            for (i, value) in offset.iter().enumerate() {
                instance_camera.target[i] -= value;
            }
            let cache = instance_camera.projection_cache();
            if !mesh.is_empty() {
                render_cartoon_tiled(
                    fb,
                    mesh,
                    &cache,
                    &TiledRenderCtx {
                        half_w,
                        half_h,
                        px_w,
                        px_h,
                        materials: options.materials,
                        transparent: true,
                        dither: options.dither,
                        include_base,
                        flat_colours: options.flat_colours,
                    },
                );
            }
            if show_ligands && options.base_visible && viz_mode != VizMode::Surface {
                render_ligands_fb(
                    fb,
                    protein,
                    &cache,
                    color_scheme,
                    [half_w, half_h],
                    MoleculePass {
                        thickness: ts,
                        transparent: true,
                    },
                    options,
                );
            }
        }
        if !options.dither {
            fb.finish_transparency();
        }
    }

    // Post-pass: blend all rasterized pixels toward a cool blue-gray fog color
    // based on their z-buffer depth.  This gives uniform depth cues across all
    // rendering modes (triangles, lines, circles).
    if !options.flat_colours {
        fb.apply_depth_tint([40, 50, 70], 0.35);
    }

    fb.drawing_glow = 0;
    super::glow::apply(fb);
    super::silhouette::apply(fb, options.silhouette);

    // Render interaction lines AFTER depth tint so their color coding stays vivid.
    if !interactions.is_empty() {
        for offset in offsets.clone() {
            let mut instance_camera = camera.clone();
            for (i, value) in offset.iter().enumerate() {
                instance_camera.target[i] -= value;
            }
            render_interactions_fb(
                fb,
                interactions,
                &instance_camera.projection_cache(),
                half_w,
                half_h,
            );
        }
    }
    fb.apply_brightness(options.brightness);
    super::axes::pixels(fb, camera, options.axes);
}

/// Convert projected coords (centered at origin) to pixel coords (top-left origin).
#[inline]
fn to_pixel(proj_x: f64, proj_y: f64, proj_z: f64, half_w: f64, half_h: f64) -> [f64; 3] {
    [proj_x + half_w, half_h - proj_y, proj_z]
}

// ---------------------------------------------------------------------------
// Tile-based parallel cartoon rasterization
// ---------------------------------------------------------------------------

/// Tile size in pixels.  64x64 is a good balance between parallelism (many
/// tiles) and per-tile overhead (triangle binning, allocation).
const TILE_SIZE: usize = 64;

/// A projected, shaded triangle ready for rasterization into tiles.
#[derive(Default)]
struct ProjectedTriangle {
    /// Screen-space vertices `[x, y, z]`.
    verts: [[f64; 3]; 3],
    /// Pre-computed flat-shaded color (Lambert applied).
    shaded: [u8; 3],
    glow: u8,
    opacity: f64,
    shaded_vertices: Option<[[u8; 3]; 3]>,
    /// Screen-space bounding box (clamped to framebuffer).
    min_x: usize,
    max_x: usize,
    min_y: usize,
    max_y: usize,
}

/// Context for tile-based cartoon rasterization, reducing parameter count.
struct TiledRenderCtx {
    half_w: f64,
    half_h: f64,
    px_w: usize,
    px_h: usize,
    materials: crate::materials::Materials,
    transparent: bool,
    dither: bool,
    include_base: bool,
    flat_colours: bool,
}

/// A rasterized tile with its position, dimensions, and pixel data.
struct RenderedTile {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    framebuffer: Framebuffer,
}

#[derive(Default)]
pub(super) struct RasterScratch {
    projected: Vec<ProjectedTriangle>,
    bins: Vec<Vec<usize>>,
    tiles: Vec<RenderedTile>,
}

/// Render the cartoon mesh using tile-based parallel rasterization.
///
/// 1. Project/shade triangles in stable source order (parallel for large meshes).
/// 2. Bin projected triangles into screen-space tiles.
/// 3. Rasterize each tile in parallel via rayon -- each tile owns its own
///    color/depth arrays so no synchronization is needed.
/// 4. Merge tile results back into the main framebuffer.
fn render_cartoon_tiled(
    fb: &mut Framebuffer,
    mesh: MeshView<'_>,
    cache: &crate::render::camera::ProjectionCache,
    ctx: &TiledRenderCtx,
) {
    let half_w = ctx.half_w;
    let half_h = ctx.half_h;
    let px_w = ctx.px_w;
    let px_h = ctx.px_h;

    // ------------------------------------------------------------------
    // Step 1: Project and shade independent triangles, retaining source order.
    // ------------------------------------------------------------------
    let protein_shader = ctx.materials.protein.shader();
    let surface_shader = ctx.materials.surface.shader();
    let mut scratch = fb.raster.take().unwrap_or_default();
    let project = |tri: &crate::render::ribbon::RibbonTriangle| {
        if tri.material.is_none() && !ctx.include_base {
            return None;
        }
        let material = tri.material.as_deref().copied().unwrap_or(if tri.surface {
            ctx.materials.surface
        } else {
            ctx.materials.protein
        });
        if material.opacity <= 0.0 || (material.opacity < 1.0) != ctx.transparent {
            return None;
        }
        let v0 = cache.project(tri.verts[0][0], tri.verts[0][1], tri.verts[0][2]);
        let v1 = cache.project(tri.verts[1][0], tri.verts[1][1], tri.verts[1][2]);
        let v2 = cache.project(tri.verts[2][0], tri.verts[2][1], tri.verts[2][2]);

        if ![v0, v1, v2]
            .iter()
            .all(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite())
        {
            return None;
        }
        let sv0 = to_pixel(v0.x, v0.y, v0.z, half_w, half_h);
        let sv1 = to_pixel(v1.x, v1.y, v1.z, half_w, half_h);
        let sv2 = to_pixel(v2.x, v2.y, v2.z, half_w, half_h);

        // Screen-space bounding box clamped to framebuffer.
        let fmin_x = sv0[0].min(sv1[0]).min(sv2[0]).floor() as isize;
        let fmax_x = sv0[0].max(sv1[0]).max(sv2[0]).ceil() as isize;
        let fmin_y = sv0[1].min(sv1[1]).min(sv2[1]).floor() as isize;
        let fmax_y = sv0[1].max(sv1[1]).max(sv2[1]).ceil() as isize;

        let min_x = fmin_x.max(0) as usize;
        let max_x = (fmax_x.max(0) as usize).min(px_w.saturating_sub(1));
        let min_y = fmin_y.max(0) as usize;
        let max_y = (fmax_y.max(0) as usize).min(px_h.saturating_sub(1));

        if min_x > max_x || min_y > max_y {
            return None;
        }

        let override_shader = tri.material.as_ref().map(|_| material.shader());
        let shader = override_shader.as_ref().unwrap_or(if tri.surface {
            &surface_shader
        } else {
            &protein_shader
        });
        // Smooth triangles use only the three vertex shades below; preparing
        // an unused face shade would add a fourth normal transform/shade.
        let shaded = if ctx.flat_colours || tri.smooth.is_some() {
            tri.color
        } else {
            let rn = cache.rotate_normal(tri.normal[0], tri.normal[1], tri.normal[2]);
            shader.shade(tri.color, rn, true)
        };
        let shaded_vertices = tri.smooth.as_ref().map(|vertices| {
            vertices.vertices().map(|(normal, colour)| {
                let colour = if tri.colour_override {
                    tri.color
                } else {
                    colour
                };
                let rn = cache.rotate_normal(normal[0], normal[1], normal[2]);
                if ctx.flat_colours {
                    colour
                } else {
                    shader.shade(colour, rn, true)
                }
            })
        });

        Some(ProjectedTriangle {
            verts: [sv0, sv1, sv2],
            shaded,
            shaded_vertices,
            opacity: material.opacity,
            glow: (material.glow * 255.).round() as u8,
            min_x,
            max_x,
            min_y,
            max_y,
        })
    };
    // Each indexed slot has one owner; stable compaction preserves depth ties
    // and alpha accumulation order. Reuse storage instead of collecting worker
    // vectors and copying a second complete projected mesh into this buffer.
    if mesh.len() >= 8192 && rayon::current_num_threads() > 1 {
        scratch
            .projected
            .resize_with(mesh.len(), ProjectedTriangle::default);
        scratch
            .projected
            .par_iter_mut()
            .zip(
                mesh.batches[0]
                    .par_iter()
                    .chain(mesh.batches[1].par_iter())
                    .chain(mesh.batches[2].par_iter()),
            )
            .with_min_len(1024)
            .for_each(|(slot, tri)| {
                if let Some(projected) = project(tri) {
                    *slot = projected;
                } else {
                    slot.opacity = 0.0;
                }
            });
        scratch.projected.retain(|t| t.opacity > 0.0);
    } else {
        scratch.projected.clear();
        scratch.projected.extend(mesh.iter().filter_map(project));
    }
    let projected = &scratch.projected;
    if projected.is_empty() {
        fb.raster = Some(scratch);
        return;
    }
    // Tiny scenes and extreme overlapping bounds are cheaper/bounded without bins.
    let references = projected
        .iter()
        .map(|t| {
            (t.max_x / TILE_SIZE - t.min_x / TILE_SIZE + 1)
                .saturating_mul(t.max_y / TILE_SIZE - t.min_y / TILE_SIZE + 1)
        })
        .sum::<usize>();
    if projected.len() < 128 || references > 8_000_000 {
        for triangle in projected {
            rasterize_into_tile(fb, 0, 0, triangle);
        }
        fb.raster = Some(scratch);
        return;
    }

    // ------------------------------------------------------------------
    // Step 2: Create tile grid and bin triangles into tiles.
    // ------------------------------------------------------------------
    let cols = px_w.div_ceil(TILE_SIZE);
    let rows = px_h.div_ceil(TILE_SIZE);
    let num_tiles = cols * rows;
    scratch.bins.resize_with(num_tiles, Vec::new);
    scratch.bins.truncate(num_tiles);
    for bin in &mut scratch.bins {
        bin.clear();
    }
    let tile_triangles = &mut scratch.bins;

    for (tri_idx, tri) in projected.iter().enumerate() {
        let tc0 = tri.min_x / TILE_SIZE;
        let tc1 = tri.max_x / TILE_SIZE;
        let tr0 = tri.min_y / TILE_SIZE;
        let tr1 = tri.max_y / TILE_SIZE;
        for tr in tr0..=tr1 {
            for tc in tc0..=tc1 {
                tile_triangles[tr * cols + tc].push(tri_idx);
            }
        }
    }

    // ------------------------------------------------------------------
    // Step 3: Rasterize tiles in parallel.
    // ------------------------------------------------------------------
    // Each tile produces its own local color and depth buffers.
    scratch.tiles.resize_with(num_tiles, || RenderedTile {
        x: 0,
        y: 0,
        w: 0,
        h: 0,
        framebuffer: Framebuffer::new(1, 1),
    });
    scratch.tiles.truncate(num_tiles);
    let render_tile = |(tile_idx, tile): (usize, &mut RenderedTile)| {
        let tri_indices = &tile_triangles[tile_idx];
        if tri_indices.is_empty() {
            tile.w = 0;
            return;
        }
        let tx = (tile_idx % cols) * TILE_SIZE;
        let ty = (tile_idx / cols) * TILE_SIZE;
        let tw = TILE_SIZE.min(px_w - tx);
        let th = TILE_SIZE.min(px_h - ty);
        tile.x = tx;
        tile.y = ty;
        tile.w = tw;
        tile.h = th;
        let target = &mut tile.framebuffer;
        target.resize_and_clear(tw, th);
        target.dither = ctx.dither;
        target.enable_geometry_depth(!fb.geometry_depth.is_empty());
        target.enable_glow(!fb.glow.is_empty());
        if ctx.transparent || !ctx.include_base {
            for ly in 0..th {
                let local = ly * tw;
                let global = (ty + ly) * px_w + tx;
                target.color[local..local + tw].copy_from_slice(&fb.color[global..global + tw]);
                target.depth[local..local + tw].copy_from_slice(&fb.depth[global..global + tw]);
                if !fb.geometry_depth.is_empty() {
                    target.geometry_depth[local..local + tw]
                        .copy_from_slice(&fb.geometry_depth[global..global + tw]);
                }
                if !fb.glow.is_empty() {
                    target.glow[local..local + tw].copy_from_slice(&fb.glow[global..global + tw]);
                }
            }
        }
        if ctx.transparent && !ctx.dither {
            target.begin_transparency();
        }
        for &index in tri_indices {
            rasterize_into_tile(target, tx, ty, &projected[index]);
        }
    };
    if projected.len() < 512 || num_tiles < 4 {
        scratch.tiles.iter_mut().enumerate().for_each(render_tile);
    } else {
        scratch
            .tiles
            .par_iter_mut()
            .enumerate()
            .for_each(render_tile);
    }

    // ------------------------------------------------------------------
    // Step 4: Merge tiles back into the main framebuffer.
    // ------------------------------------------------------------------
    for tile in &scratch.tiles {
        if tile.w == 0 {
            continue;
        }
        for ly in 0..tile.h {
            let ti = ly * tile.w;
            let fi = (tile.y + ly) * px_w + tile.x;
            if !fb.geometry_depth.is_empty() {
                fb.geometry_depth[fi..fi + tile.w]
                    .copy_from_slice(&tile.framebuffer.geometry_depth[ti..ti + tile.w]);
            }
            if !fb.glow.is_empty() {
                fb.glow[fi..fi + tile.w].copy_from_slice(&tile.framebuffer.glow[ti..ti + tile.w]);
            }
            if fb.accumulating {
                let global = fb.transparency.as_mut().unwrap();
                let local = tile.framebuffer.transparency.as_ref().unwrap();
                global.accum[fi..fi + tile.w].copy_from_slice(&local.accum[ti..ti + tile.w]);
                global.reveal[fi..fi + tile.w].copy_from_slice(&local.reveal[ti..ti + tile.w]);
                global.nearest[fi..fi + tile.w].copy_from_slice(&local.nearest[ti..ti + tile.w]);
            } else {
                fb.color[fi..fi + tile.w].copy_from_slice(&tile.framebuffer.color[ti..ti + tile.w]);
                fb.depth[fi..fi + tile.w].copy_from_slice(&tile.framebuffer.depth[ti..ti + tile.w]);
            }
        }
    }
    // Release pathological old capacities after a major scene/viewport shrink.
    if scratch.projected.capacity() > scratch.projected.len().max(4096) * 4 {
        scratch.projected.shrink_to_fit();
    }
    for bin in &mut scratch.bins {
        if bin.capacity() > bin.len().max(256) * 4 {
            bin.shrink_to_fit();
        }
    }
    fb.raster = Some(scratch);
}

/// Rasterize a single projected triangle into a tile's local buffers.
///
/// The algorithm is identical to `Framebuffer::rasterize_triangle_depth` but
/// operates on tile-local coordinate arrays.  `tx`/`ty` are the pixel
/// coordinates of the tile's top-left corner in the full framebuffer.
#[inline]
fn rasterize_into_tile(tile: &mut Framebuffer, tx: usize, ty: usize, tri: &ProjectedTriangle) {
    let tw = tile.width;
    let th = tile.height;
    let [v0, v1, v2] = tri.verts;

    // Clamp the triangle's bounding box to this tile.
    let min_x = tri.min_x.max(tx);
    let max_x = tri.max_x.min((tx + tw).saturating_sub(1));
    let min_y = tri.min_y.max(ty);
    let max_y = tri.max_y.min((ty + th).saturating_sub(1));

    if min_x > max_x || min_y > max_y {
        return;
    }

    // Barycentric denominator (same math as `rasterize_triangle_depth`).
    let denom = (v1[1] - v2[1]) * (v0[0] - v2[0]) + (v2[0] - v1[0]) * (v0[1] - v2[1]);
    if denom.abs() < 1e-12 {
        return; // degenerate triangle
    }
    let inv_denom = 1.0 / denom;

    let u_x_step = (v1[1] - v2[1]) * inv_denom;
    let v_x_step = (v2[1] - v0[1]) * inv_denom;
    let u_y_coeff = (v2[0] - v1[0]) * inv_denom;
    let v_y_coeff = (v0[0] - v2[0]) * inv_denom;

    for py in min_y..=max_y {
        let pf_y = py as f64 + 0.5;
        let dy = pf_y - v2[1];
        let u_y = u_y_coeff * dy;
        let v_y = v_y_coeff * dy;

        for px in min_x..=max_x {
            let pf_x = px as f64 + 0.5;
            let dx = pf_x - v2[0];

            let u = u_x_step * dx + u_y;
            let v = v_x_step * dx + v_y;
            let w = 1.0 - u - v;

            if u >= -1e-6 && v >= -1e-6 && w >= -1e-6 {
                // Count a shared edge only once when accumulating alpha.
                if tri.opacity < 1.0 && !tile.dither {
                    let inclusive = |a: [f64; 3], b: [f64; 3]| {
                        let (a, b) = if denom > 0.0 { (a, b) } else { (b, a) };
                        b[1] > a[1] || (b[1] == a[1] && b[0] < a[0])
                    };
                    let accepted =
                        |value: f64, a, b| value > 1e-8 || (value.abs() <= 1e-8 && inclusive(a, b));
                    if !accepted(u, v1, v2) || !accepted(v, v2, v0) || !accepted(w, v0, v1) {
                        continue;
                    }
                }
                let z = (u * v0[2] + v * v1[2] + w * v2[2]) as f32;
                let lx = px - tx;
                let ly = py - ty;
                let ti = ly * tw + lx;
                if z < tile.depth[ti] {
                    let shaded = tri.shaded_vertices.map_or(tri.shaded, |colours| {
                        std::array::from_fn(|c| {
                            (u * f64::from(colours[0][c])
                                + v * f64::from(colours[1][c])
                                + w * f64::from(colours[2][c]))
                            .clamp(0.0, 255.0) as u8
                        })
                    });
                    tile.drawing_glow = tri.glow;
                    tile.blend_pixel(lx, ly, z, shaded, tri.opacity);
                }
            }
        }
    }
}

/// Render backbone CA trace to framebuffer.
fn render_backbone_fb(
    fb: &mut Framebuffer,
    protein: &Protein,
    camera: &crate::render::camera::ProjectionCache,
    color_scheme: &ColorScheme,
    half_w: f64,
    half_h: f64,
    ts: f64,
) {
    for chain in &protein.chains {
        let mut prev: Option<([f64; 3], [u8; 3])> = None;
        for residue in &chain.residues {
            if let Some(ca) = residue.atoms.iter().find(|a| a.is_backbone) {
                let p = camera.project(ca.x, ca.y, ca.z);
                let px = to_pixel(p.x, p.y, p.z, half_w, half_h);
                let color = color_to_rgb(color_scheme.residue_color(residue, chain));
                fb.draw_circle_z(px[0], px[1], px[2], 2.5 * ts, color);
                if let Some((prev_px, prev_color)) = prev {
                    fb.draw_thick_line_3d(prev_px, px, prev_color, 2.0 * ts);
                }
                prev = Some((px, color));
            }
        }
    }
}

/// Render wireframe mode to framebuffer.
///
/// All atoms are always rendered (the integer underflow fix in `draw_circle_z`
/// prevents the freeze that previously required skipping atoms for large
/// proteins).  Small dots are drawn at every atom position so that atoms are
/// visible at bond intersections.
fn render_wireframe_fb(
    fb: &mut Framebuffer,
    protein: &Protein,
    camera: &crate::render::camera::ProjectionCache,
    color_scheme: &ColorScheme,
    half: [f64; 2],
    ts: f64,
    options: RenderOptions,
) {
    let [half_w, half_h] = half;
    for chain in &protein.chains {
        for residue in &chain.residues {
            let projected: Vec<_> = residue
                .atoms
                .iter()
                .filter(|a| visible(&a.element, options))
                .map(|a| {
                    let p = camera.project(a.x, a.y, a.z);
                    let px = to_pixel(p.x, p.y, p.z, half_w, half_h);
                    let color = color_to_rgb(color_scheme.atom_color(a, residue, chain));
                    (a, px, color)
                })
                .collect();

            // Draw small dots at atom positions so atoms are visible at bond
            // intersections.
            for (_, px, color) in &projected {
                fb.draw_circle_z(px[0], px[1], px[2], 1.5 * ts, *color);
            }

            // Intra-residue bonds (thick lines)
            for i in 0..projected.len() {
                for j in (i + 1)..projected.len() {
                    let (a1, p1, c1) = &projected[i];
                    let (a2, p2, _) = &projected[j];
                    if atoms_bonded(&a1.element, a1.x, a1.y, a1.z, &a2.element, a2.x, a2.y, a2.z) {
                        fb.draw_thick_line_3d(*p1, *p2, *c1, 1.5 * ts * options.bond_scale);
                    }
                }
            }
        }

        // Inter-residue bonds: peptide (C->N) for proteins,
        // phosphodiester (O3'->P) for nucleic acids
        for i in 0..chain.residues.len().saturating_sub(1) {
            let res_curr = &chain.residues[i];
            let res_next = &chain.residues[i + 1];

            let (from_atom, to_atom) = match chain.molecule_type {
                MoleculeType::RNA | MoleculeType::DNA => {
                    let o3 = res_curr.atoms.iter().find(|a| a.name.trim() == "O3'");
                    let p = res_next.atoms.iter().find(|a| a.name.trim() == "P");
                    (o3, p)
                }
                MoleculeType::Protein => {
                    let c = res_curr.atoms.iter().find(|a| a.name.trim() == "C");
                    let n = res_next.atoms.iter().find(|a| a.name.trim() == "N");
                    (c, n)
                }
                MoleculeType::SmallMolecule => (None, None),
            };

            if let (Some(a1), Some(a2)) = (from_atom, to_atom) {
                let p1 = camera.project(a1.x, a1.y, a1.z);
                let p2 = camera.project(a2.x, a2.y, a2.z);
                let px1 = to_pixel(p1.x, p1.y, p1.z, half_w, half_h);
                let px2 = to_pixel(p2.x, p2.y, p2.z, half_w, half_h);
                let color = color_to_rgb(color_scheme.atom_color(a1, res_curr, chain));
                fb.draw_thick_line_3d(px1, px2, color, 1.5 * ts * options.bond_scale);
            }
        }
    }
}

/// Render small molecules: ball-and-stick for ligands, spheres for ions.
struct MoleculePass {
    thickness: f64,
    transparent: bool,
}
fn render_ligands_fb(
    fb: &mut Framebuffer,
    protein: &Protein,
    camera: &crate::render::camera::ProjectionCache,
    color_scheme: &ColorScheme,
    half: [f64; 2],
    pass: MoleculePass,
    options: RenderOptions,
) {
    let [half_w, half_h] = half;
    let MoleculePass {
        thickness: ts,
        transparent,
    } = pass;
    for ligand in &protein.ligands {
        match ligand.ligand_type {
            LigandType::Ion | LigandType::NearbyIon => {
                // Single sphere for ions (larger radius)
                if let Some(atom) = ligand
                    .atoms
                    .first()
                    .filter(|a| visible(&a.element, options))
                {
                    let color = color_to_rgb(color_scheme.ligand_atom_color(atom, ligand));
                    let material = color_scheme
                        .group_material([atom.x, atom.y, atom.z])
                        .as_deref()
                        .copied()
                        .unwrap_or(options.materials.ions);
                    if (material.opacity < 1.0) == transparent {
                        camera
                            .sphere(atom.x, atom.y, atom.z, 0.9 * options.ion_radius_scale)
                            .with_material(if options.flat_colours {
                                material.unlit()
                            } else {
                                material
                            })
                            .draw(fb, color);
                    }
                }
            }
            LigandType::Ligand => {
                // Ball-and-stick: atom spheres + bond sticks
                let projected: Vec<_> = ligand
                    .atoms
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| visible(&a.element, options))
                    .map(|(index, a)| {
                        let p = camera.project(a.x, a.y, a.z);
                        let px = to_pixel(p.x, p.y, p.z, half_w, half_h);
                        let color = color_to_rgb(color_scheme.ligand_atom_color(a, ligand));
                        (index, a, px, color)
                    })
                    .collect();

                // Visual radii in angstroms, so zoom and export resolution agree.
                // These are display radii, not a change to molecular coordinates.
                for (_, atom, _, color) in &projected {
                    let material = color_scheme
                        .group_material([atom.x, atom.y, atom.z])
                        .as_deref()
                        .copied()
                        .unwrap_or(options.materials.ligands);
                    if (material.opacity < 1.0) != transparent {
                        continue;
                    }
                    let radius = match atom.element.trim().to_ascii_uppercase().as_str() {
                        "H" | "D" | "T" => 0.2,
                        "N" | "O" => 0.4,
                        "S" | "P" => 0.5,
                        "FE" | "ZN" | "MG" => 0.6,
                        _ => 0.35,
                    };
                    camera
                        .sphere(atom.x, atom.y, atom.z, radius * options.ligand_radius_scale)
                        .with_material(if options.flat_colours {
                            material.unlit()
                        } else {
                            material
                        })
                        .draw(fb, *color);
                }

                if transparent {
                    continue;
                }
                fb.drawing_glow = (options.materials.ligands.glow * 255.).round() as u8;
                let mut draw_bond = |i: usize, j: usize| {
                    let (_, _, p1, c1) = &projected[i];
                    let (_, _, p2, _) = &projected[j];
                    fb.draw_thick_line_3d(*p1, *p2, *c1, 1.5 * ts * options.bond_scale);
                };
                if let Some(bonds) = &ligand.bonds {
                    // O(atoms + bonds), including after hiding hydrogen atoms.
                    let mut visible = vec![None; ligand.atoms.len()];
                    for (i, &(index, _, _, _)) in projected.iter().enumerate() {
                        visible[index] = Some(i);
                    }
                    for &[a, b] in bonds {
                        if let (Some(i), Some(j)) = (visible[a], visible[b]) {
                            draw_bond(i, j);
                        }
                    }
                } else {
                    for i in 0..projected.len() {
                        for j in i + 1..projected.len() {
                            if ligand.bonded(projected[i].0, projected[j].0) {
                                draw_bond(i, j);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Render non-covalent interaction lines as dashed segments in the framebuffer.
fn render_interactions_fb(
    fb: &mut Framebuffer,
    interactions: &[Interaction],
    camera: &crate::render::camera::ProjectionCache,
    half_w: f64,
    half_h: f64,
) {
    for interaction in interactions {
        let p1 = camera.project(
            interaction.atom_a[0],
            interaction.atom_a[1],
            interaction.atom_a[2],
        );
        let p2 = camera.project(
            interaction.atom_b[0],
            interaction.atom_b[1],
            interaction.atom_b[2],
        );
        let px1 = to_pixel(p1.x, p1.y, p1.z, half_w, half_h);
        let px2 = to_pixel(p2.x, p2.y, p2.z, half_w, half_h);
        let color = interaction_color(interaction.interaction_type);
        fb.draw_dashed_line_3d(px1, px2, color, 4.0, 3.0);
    }
}

/// Map interaction type to an RGB color for rendering.
fn interaction_color(t: InteractionType) -> [u8; 3] {
    match t {
        InteractionType::HydrogenBond => [0, 220, 255], // cyan
        InteractionType::SaltBridge => [255, 80, 80],   // red
        InteractionType::HydrophobicContact => [220, 200, 60], // yellow
        InteractionType::Other => [160, 160, 160],      // gray
    }
}

#[cfg(test)]
mod occlusion_tests {
    use super::*;

    fn square(z: f64, color: [u8; 3]) -> Vec<RibbonTriangle> {
        vec![
            RibbonTriangle {
                surface: false,
                material: None,
                smooth: None,
                colour_override: false,
                verts: [[-4.0, -4.0, z], [4.0, -4.0, z], [4.0, 4.0, z]],
                color,
                normal: [0.0, 0.0, 1.0],
            },
            RibbonTriangle {
                surface: false,
                material: None,
                smooth: None,
                colour_override: false,
                verts: [[-4.0, -4.0, z], [4.0, 4.0, z], [-4.0, 4.0, z]],
                color,
                normal: [0.0, 0.0, 1.0],
            },
        ]
    }

    #[test]
    fn shared_periodic_instances_match_explicit_meshes_including_transparency() {
        let protein = Protein {
            name: "instances".into(),
            chains: vec![],
            ligands: vec![],
        };
        let colors = ColorScheme::new(crate::render::color::ColorSchemeType::Chain, 0);
        let mut camera = Camera::default();
        camera.rot_x = 0.;
        camera.rot_y = 0.;
        camera.rot_z = 0.;
        camera.zoom = 4.;
        let mesh = square(0., [230, 150, 20]);
        let images = crate::periodic_images::Images {
            counts: [1, 0, 1],
            symmetric: true,
            vectors: Some([[6., 0., 0.], [1., 8., 0.], [2., 0., 2.]]),
        };
        let duplicated: Vec<_> = images
            .offsets()
            .flat_map(|offset| {
                mesh.iter().map(move |tri| {
                    let mut copy = tri.clone();
                    copy.verts = tri.verts.map(|v| std::array::from_fn(|i| v[i] + offset[i]));
                    copy
                })
            })
            .collect();
        for opacity in [1., 0.4] {
            for dither in [false, true] {
                let mut options = RenderOptions {
                    flat_colours: true,
                    dither,
                    ..Default::default()
                };
                options.materials.protein.opacity = opacity;
                let expected = render_hd_framebuffer(
                    &protein,
                    &camera,
                    &colors,
                    VizMode::Cartoon,
                    151.,
                    101.,
                    &duplicated,
                    false,
                    &[],
                    options,
                );
                options.periodic_images = images;
                let actual = render_hd_framebuffer(
                    &protein,
                    &camera,
                    &colors,
                    VizMode::Cartoon,
                    151.,
                    101.,
                    &mesh,
                    false,
                    &[],
                    options,
                );
                assert_eq!(actual.color, expected.color);
                assert_eq!(actual.depth, expected.depth);
            }
        }
    }

    #[test]
    fn translucent_silhouettes_keep_interior_colour_for_all_widths() {
        let protein = Protein {
            name: "outline".into(),
            chains: vec![],
            ligands: vec![],
        };
        let colours = ColorScheme::new(crate::render::color::ColorSchemeType::Chain, 0);
        let mut camera = Camera::default();
        camera.rot_x = 0.;
        camera.rot_y = 0.;
        camera.rot_z = 0.;
        camera.zoom = 8.;
        let mesh = square(0., [240, 160, 30]);
        for dither in [true, false] {
            for width in [1, 2, 4, 6] {
                let mut options = RenderOptions {
                    dither,
                    ..Default::default()
                };
                options.materials.protein.opacity = 0.35;
                options.silhouette = super::super::silhouette::Silhouette {
                    enabled: true,
                    width,
                    ..Default::default()
                };
                let fb = render_hd_framebuffer(
                    &protein,
                    &camera,
                    &colours,
                    VizMode::Cartoon,
                    101.,
                    101.,
                    &mesh,
                    false,
                    &[],
                    options,
                );
                let centre = (40..60).flat_map(|y| (40..60).map(move |x| y * 101 + x));
                let visible: Vec<_> = centre.filter(|&i| fb.depth[i].is_finite()).collect();
                assert!(!visible.is_empty());
                assert!(
                    visible
                        .iter()
                        .all(|&i| !fb.is_outline(i) && fb.color[i] != [0; 3]),
                    "dither={dither} width={width}"
                );
                assert!(fb.outline.iter().any(|&v| v));
            }
        }
    }

    #[test]
    fn flat_colours_preserve_exact_rgb_and_depth_without_lighting_fog_or_stipple() {
        let protein = Protein {
            name: "flat".into(),
            chains: vec![],
            ligands: vec![],
        };
        let colors = ColorScheme::new(crate::render::color::ColorSchemeType::Chain, 0);
        let mut camera = Camera::default();
        camera.rot_x = 0.0;
        camera.rot_y = 0.0;
        camera.rot_z = 0.0;
        camera.zoom = 8.0;
        let rgb = [29, 137, 211];
        let mut mesh = square(0.0, rgb);
        mesh[0].normal = [0.0, 1.0, 0.0];
        mesh[1].normal = [1.0, 0.0, 0.0];
        for tri in &mut mesh {
            for v in &mut tri.verts {
                v[2] = v[0] * 0.2;
            }
        }
        let draw = |flat, alpha| {
            let mut options = RenderOptions {
                flat_colours: flat,
                dither: true,
                ..Default::default()
            };
            options.materials.protein.opacity = alpha;
            render_hd_framebuffer(
                &protein,
                &camera,
                &colors,
                VizMode::Cartoon,
                101.0,
                101.0,
                &mesh,
                false,
                &[],
                options,
            )
        };
        let flat = draw(true, 1.0);
        let lit = draw(false, 1.0);
        assert_eq!(flat.depth, lit.depth);
        assert!(flat.depth.iter().any(|d| d.is_finite()));
        for (rgb_at_pixel, d) in flat.color.iter().zip(&flat.depth) {
            if d.is_finite() {
                assert_eq!(*rgb_at_pixel, rgb);
            }
        }
        assert!(lit.color.iter().zip(&flat.color).any(|(a, b)| a != b));
        let alpha = draw(true, 0.25);
        // Transparent edges use the top-left fill rule. The interior must
        // stay continuous instead of losing Bayer-patterned rows or columns.
        for y in 20..80 {
            for x in 20..80 {
                assert!(alpha.depth[y * 101 + x].is_finite());
            }
        }
        assert!(!alpha.dither);
    }

    #[test]
    fn ion_spheres_share_ribbon_surface_depth_at_terminal_and_export_resolutions() {
        use crate::model::protein::{Atom, Ligand};
        let mut protein = Protein {
            name: "synthetic occlusion".into(),
            chains: vec![],
            ligands: vec![Ligand {
                name: "ZN".into(),
                chain_id: "Z".into(),
                seq_num: 1,
                ligand_type: LigandType::Ion,
                bonds: None,
                atoms: vec![Atom {
                    name: "ZN".into(),
                    element: "Zn".into(),
                    x: 0.0,
                    y: 0.0,
                    z: 3.0,
                    b_factor: 0.0,
                    charge: None,
                    is_backbone: false,
                    is_hetero: true,
                }],
            }],
        };
        let colors = ColorScheme::new(crate::render::color::ColorSchemeType::Element, 0);
        for projection in [
            crate::render::camera::Projection::Orthographic,
            crate::render::camera::Projection::Perspective,
        ] {
            for size in [101, 401] {
                let mut camera = Camera::default();
                camera.rot_x = 0.0;
                camera.rot_y = 0.0;
                camera.rot_z = 0.0;
                camera.zoom = size as f64 / 10.0;
                camera.projection = projection;
                let mesh = square(0.0, [40, 180, 120]);
                let render = |protein: &Protein| {
                    render_hd_framebuffer(
                        protein,
                        &camera,
                        &colors,
                        VizMode::Cartoon,
                        size as f64,
                        size as f64,
                        &mesh,
                        true,
                        &[],
                        RenderOptions::default(),
                    )
                };
                protein.ligands[0].atoms[0].z = 3.0;
                let hidden = render(&protein);
                assert_eq!(
                    hidden.depth[(size / 2) * size + size / 2],
                    0.0,
                    "rear ion occluded by cartoon"
                );
                protein.ligands[0].atoms[0].z = 0.4;
                let crossing = render(&protein);
                let front = camera.project(0.0, 0.0, -0.5).z as f32;
                assert!((crossing.depth[(size / 2) * size + size / 2] - front).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn alpha_preserves_shared_edges_and_opaque_occlusion_and_dithers_for_text() {
        let protein = Protein {
            name: "alpha".into(),
            chains: vec![],
            ligands: vec![],
        };
        let colours = ColorScheme::new(crate::render::color::ColorSchemeType::Chain, 0);
        let mut camera = Camera::default();
        camera.zoom = 8.0;
        let mut mesh = square(0.0, [200, 80, 40]);
        for tri in &mut mesh {
            tri.surface = true;
        }
        let mut options = RenderOptions::default();
        options.materials.surface.opacity = 0.5;
        let draw = |mesh: &[RibbonTriangle], options| {
            render_hd_framebuffer(
                &protein,
                &camera,
                &colours,
                VizMode::Surface,
                101.0,
                101.0,
                mesh,
                false,
                &[],
                options,
            )
        };
        let fb = draw(&mesh, options);
        let rgba = fb.to_rgba_image();
        assert!(
            (i32::from(rgba.get_pixel(50, 50)[3]) - 128).abs() <= 1,
            "shared diagonal is not counted twice"
        );
        let mut opaque = square(-2.0, [40, 180, 80]);
        opaque.extend(mesh.clone());
        let front = draw(&opaque, options);
        assert_eq!(front.to_rgba_image().get_pixel(50, 50)[3], 255);
        assert!((front.depth[50 * 101 + 50] + 2.0).abs() < 1e-5);
        let mut reordered = mesh.clone();
        reordered.reverse();
        assert_eq!(draw(&reordered, options).to_rgba_image(), rgba);
        options.dither = true;
        let dotted = draw(&mesh, options);
        let count = (35..67)
            .flat_map(|y| (35..67).map(move |x| y * 101 + x))
            .filter(|&i| dotted.depth[i].is_finite())
            .count();
        assert!((count as f64 / 1024.0 - 0.5).abs() < 0.02);
        assert_eq!(dotted.to_rgba_image().get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn atom_visibility_and_bond_width_are_visual_controls() {
        let mut protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        protein.chains.truncate(1);
        protein.chains[0].residues.truncate(1);
        protein.ligands.clear();
        let residue = &mut protein.chains[0].residues[0];
        let mut carbon = residue
            .atoms
            .iter()
            .find(|a| a.element == "C")
            .unwrap()
            .clone();
        carbon.x = 0.0;
        carbon.y = 0.0;
        carbon.z = 0.0;
        let mut hydrogen = carbon.clone();
        hydrogen.element = "H".into();
        hydrogen.name = "H".into();
        hydrogen.x = 1.09;
        residue.atoms = vec![carbon, hydrogen];
        let mut camera = Camera::default();
        camera.zoom = 15.0;
        let colors = ColorScheme::new(crate::render::color::ColorSchemeType::Element, 1);
        let draw = |options| {
            render_hd_framebuffer(
                &protein,
                &camera,
                &colors,
                VizMode::Wireframe,
                80.0,
                80.0,
                &[],
                false,
                &[],
                options,
            )
        };
        let hidden = draw(RenderOptions::default());
        let shown = draw(RenderOptions {
            hydrogens: true,
            bond_scale: 0.8,
            ..Default::default()
        });
        let wide = draw(RenderOptions {
            hydrogens: true,
            bond_scale: 2.0,
            ..Default::default()
        });
        let coverage = |fb: &Framebuffer| fb.depth.iter().filter(|d| d.is_finite()).count();
        assert!(coverage(&shown) > coverage(&hidden));
        assert!(coverage(&wide) > coverage(&shown));
        assert_eq!(protein.chains[0].residues[0].atoms.len(), 2);
        assert_eq!(protein.chains[0].residues[0].atoms[1].x, 1.09);
        assert!(!visible("D", RenderOptions::default()));
        assert!(!visible("t", RenderOptions::default()));
    }

    #[test]
    fn ion_and_ligand_radius_controls_change_coverage_independently() {
        use crate::model::protein::{Atom, Ligand};
        for kind in [LigandType::Ion, LigandType::Ligand] {
            let protein = Protein {
                name: "radius controls".into(),
                chains: vec![],
                ligands: vec![Ligand {
                    name: "ZN".into(),
                    chain_id: "Z".into(),
                    seq_num: 1,
                    ligand_type: kind,
                    bonds: None,
                    atoms: vec![Atom {
                        name: "ZN".into(),
                        element: "Zn".into(),
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        b_factor: 0.0,
                        charge: None,
                        is_backbone: false,
                        is_hetero: true,
                    }],
                }],
            };
            let colours = ColorScheme::new(crate::render::color::ColorSchemeType::Element, 0);
            for projection in [
                crate::render::camera::Projection::Orthographic,
                crate::render::camera::Projection::Perspective,
            ] {
                let mut camera = Camera::default();
                camera.zoom = 25.0;
                camera.projection = projection;
                let render = |options| {
                    render_hd_framebuffer(
                        &protein,
                        &camera,
                        &colours,
                        VizMode::Cartoon,
                        201.0,
                        201.0,
                        &[],
                        true,
                        &[],
                        options,
                    )
                };
                let base = render(RenderOptions::default());
                let mut active = RenderOptions::default();
                let mut other = RenderOptions::default();
                if kind == LigandType::Ion {
                    active.ion_radius_scale = 2.0;
                    other.ligand_radius_scale = 2.0;
                } else {
                    active.ligand_radius_scale = 2.0;
                    other.ion_radius_scale = 2.0;
                }
                let coverage = |fb: &Framebuffer| fb.depth.iter().filter(|d| d.is_finite()).count();
                assert!(coverage(&render(active)) > coverage(&base) * 3);
                assert_eq!(render(other).depth, base.depth);
                assert_eq!(protein.ligands[0].atoms[0].x, 0.0);
            }
        }
    }

    #[test]
    fn parallel_projection_preserves_batches_depth_ties_and_transparency() {
        let protein = Protein {
            name: "parallel".into(),
            chains: vec![],
            ligands: vec![],
        };
        let colours = ColorScheme::new(crate::render::color::ColorSchemeType::Chain, 0);
        let mut mesh = Vec::new();
        let smooth = std::sync::Arc::new(vec![
            ([0.0, 0.0, -1.0], [210, 40, 80]),
            ([0.0, 0.6, -0.8], [40, 210, 80]),
            ([0.6, 0.0, -0.8], [80, 40, 210]),
        ]);
        for i in 0..4500 {
            for mut tri in square((i % 5) as f64, [(i % 256) as u8, 100, 180]) {
                for v in &mut tri.verts {
                    v[0] += (i % 21) as f64 - 10.0;
                }
                tri.surface = i % 3 == 0;
                if i % 7 == 0 {
                    tri.smooth = Some(crate::render::ribbon::SmoothTriangle {
                        values: smooth.clone(),
                        offset: 0,
                    });
                }
                if i % 11 == 0 {
                    tri.material = Some(std::sync::Arc::new(crate::materials::Material {
                        opacity: 0.35,
                        glow: 0.2,
                        ..Default::default()
                    }));
                }
                mesh.push(tri);
            }
        }
        // Empty and uneven batches exercise ordered concatenation as well.
        for split in [0, 1357, mesh.len()] {
            let view = MeshView {
                batches: [&mesh[..split], &[], &mesh[split..]],
            };
            for dither in [false, true] {
                let mut options = RenderOptions {
                    dither,
                    ..Default::default()
                };
                options.materials.surface.opacity = 0.6;
                let render = |threads| {
                    rayon::ThreadPoolBuilder::new()
                        .num_threads(threads)
                        .build()
                        .unwrap()
                        .install(|| {
                            render_hd_framebuffer(
                                &protein,
                                &Camera::default(),
                                &colours,
                                VizMode::Cartoon,
                                129.0,
                                81.0,
                                view,
                                false,
                                &[],
                                options,
                            )
                        })
                };
                let serial = render(1);
                let parallel = render(2);
                assert_eq!(serial.color, parallel.color);
                assert_eq!(serial.depth, parallel.depth);
                assert_eq!(serial.glow, parallel.glow);
                assert_eq!(serial.to_rgba_image(), parallel.to_rgba_image());
            }
        }
    }

    #[test]
    fn sparse_tiles_match_scalar_raster_and_reused_pixels_are_cleared() {
        let protein = Protein {
            name: "tiles".into(),
            chains: vec![],
            ligands: vec![],
        };
        let colors = ColorScheme::new(crate::render::color::ColorSchemeType::Chain, 0);
        let camera = Camera::default();
        let cache = camera.projection_cache();
        let mut mesh = square(0.0, [200, 50, 100]);
        mesh.extend(square(3.0, [0, 100, 255]).into_iter().map(|mut tri| {
            for vertex in &mut tri.verts {
                vertex[0] += 60.0;
                vertex[1] -= 35.0;
            }
            tri
        }));
        let mut expected = Framebuffer::new(257, 131);
        for tri in &mesh {
            let verts = tri.verts.map(|v| {
                let p = cache.project(v[0], v[1], v[2]);
                to_pixel(p.x, p.y, p.z, 128.5, 65.5)
            });
            expected.rasterize_triangle_depth(
                &crate::render::framebuffer::Triangle {
                    verts,
                    color: tri.color,
                    normal: cache.rotate_normal(tri.normal[0], tri.normal[1], tri.normal[2]),
                },
                default_light_dir(),
            );
        }
        expected.apply_depth_tint([40, 50, 70], 0.35);
        let mut actual = Framebuffer::new(1, 1);
        render_hd_framebuffer_into(
            &mut actual,
            &protein,
            &camera,
            &colors,
            VizMode::Cartoon,
            257.0,
            131.0,
            &mesh,
            false,
            &[],
            RenderOptions::default(),
        );
        assert_eq!(actual.color, expected.color);
        assert_eq!(actual.depth, expected.depth);
        render_hd_framebuffer_into(
            &mut actual,
            &protein,
            &camera,
            &colors,
            VizMode::Cartoon,
            257.0,
            131.0,
            &[],
            false,
            &[],
            RenderOptions::default(),
        );
        assert!(actual.color.iter().all(|c| *c == [0, 0, 0]));
        assert!(actual.depth.iter().all(|d| *d == f32::INFINITY));
    }

    #[test]
    fn opaque_chains_occlude_in_both_draw_orders_and_reverse_when_rotated() {
        let protein = Protein {
            name: "overlap".into(),
            chains: vec![],
            ligands: vec![],
        };
        let colors = ColorScheme::new(crate::render::color::ColorSchemeType::Chain, 0);
        for reversed in [false, true] {
            let mut mesh = square(-5.0, [255, 0, 0]);
            mesh.extend(square(5.0, [0, 0, 255]));
            if reversed {
                mesh.reverse();
            }
            for rotated in [false, true] {
                let mut camera = Camera::default();
                if rotated {
                    camera.rot_y = std::f64::consts::PI;
                }
                let fb = render_hd_framebuffer(
                    &protein,
                    &camera,
                    &colors,
                    VizMode::Cartoon,
                    16.0,
                    16.0,
                    &mesh,
                    false,
                    &[],
                    RenderOptions::default(),
                );
                let color = fb.color[8 * 16 + 8];
                assert!(fb.depth[8 * 16 + 8] < 0.0);
                if rotated {
                    assert!(color[2] > color[0]);
                } else {
                    assert!(color[0] > color[2]);
                }
            }
        }
    }
}
