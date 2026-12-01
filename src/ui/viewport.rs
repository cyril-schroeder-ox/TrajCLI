use image::DynamicImage;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use ratatui_image::picker::ProtocolType;
use ratatui_image::{Image, Resize};

use crate::app::{App, RenderMode};
use crate::model::interface::Interaction;
use crate::render::framebuffer::{
    Framebuffer, framebuffer_to_ascii_widget, framebuffer_to_blocks_widget,
    framebuffer_to_braille_widget, framebuffer_to_octant_widget,
};
use crate::render::hd;
use crate::render::kitty_png::KittyPngImage;

/// Retain rasterized cells and encoded graphics while only controls change.
type ViewportKey = ([u64; 32], [u64; 24], [u64; 16], [u64; 13], [u64; 6]);
#[derive(Default)]
pub struct TextViewportCache {
    key: Option<ViewportKey>,
    buffer: Option<Buffer>,
    framebuffer: Option<Framebuffer>,
    pub rasterizations: u64,
    pub work_us: [u128; 3],
    pub(crate) pick_key: Option<crate::picking::Stamp>,
    pub capture_requested: bool,
    pub recording_pixels: Option<image::RgbImage>,
}

impl TextViewportCache {
    /// Cell-relative projected position and depth of the front molecular sample.
    pub fn pick_point(&self, area: Rect, col: u16, row: u16) -> Option<[f64; 3]> {
        let fb = self.framebuffer.as_ref()?;
        let x0 = usize::from(col) * fb.width / usize::from(area.width.max(1));
        let x1 = (usize::from(col + 1) * fb.width / usize::from(area.width.max(1))).min(fb.width);
        let y0 = usize::from(row) * fb.height / usize::from(area.height.max(1));
        let y1 =
            (usize::from(row + 1) * fb.height / usize::from(area.height.max(1))).min(fb.height);
        let (x, y, z) = (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y, fb.depth[y * fb.width + x])))
            .filter(|&(x, y, z)| z.is_finite() && !fb.is_context(y * fb.width + x))
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        Some([
            (x as f64 + 0.5 - fb.width as f64 * 0.5) * f64::from(area.width) / fb.width as f64,
            (fb.height as f64 * 0.5 - (y as f64 + 0.5)) * f64::from(area.height) / fb.height as f64,
            f64::from(z),
        ])
    }
    pub fn pick_depth(&self, area: Rect, col: u16, row: u16) -> Option<f32> {
        let fb = self.framebuffer.as_ref()?;
        let x = usize::from(col) * fb.width / usize::from(area.width.max(1));
        let end_x =
            (usize::from(col + 1) * fb.width / usize::from(area.width.max(1))).min(fb.width);
        let y = usize::from(row) * fb.height / usize::from(area.height.max(1));
        let end_y =
            (usize::from(row + 1) * fb.height / usize::from(area.height.max(1))).min(fb.height);
        (y..end_y)
            .flat_map(|y| {
                (x..end_x).filter_map(move |x| {
                    let i = y * fb.width + x;
                    (!fb.is_context(i)).then_some(fb.depth[i])
                })
            })
            .filter(|z| z.is_finite())
            .min_by(f32::total_cmp)
    }

    pub fn recording_cells(&self) -> Option<&Buffer> {
        self.buffer.as_ref()
    }
}

pub fn render_viewport_cached(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    cache: &mut TextViewportCache,
    geometry: u64,
    truecolor: bool,
) {
    cache.work_us = [0; 3];
    cache.pick_key = None;
    if let Some(error) = &app.geometry_error {
        frame.render_widget(
            ratatui::widgets::Paragraph::new(error.as_str())
                .wrap(ratatui::widgets::Wrap { trim: true }),
            area,
        );
        return;
    }
    if area.is_empty() {
        return;
    }
    cache.pick_key = Some(crate::picking::paint_key(app, area, geometry));
    let c = &app.camera;
    let key = [
        geometry,
        area.width as u64,
        area.height as u64,
        c.rot_x.to_bits(),
        c.rot_y.to_bits(),
        c.rot_z.to_bits(),
        c.zoom.to_bits(),
        c.pan_x.to_bits(),
        c.pan_y.to_bits(),
        c.distance.to_bits(),
        c.projection as u64,
        app.render_mode as u64,
        app.viz_mode as u64,
        app.color_scheme.scheme_type as u64,
        app.color_scheme.chain_palette() as u64,
        app.color_scheme
            .colormap()
            .map_or(0, crate::colours::Map::key),
        app.show_ligands as u64,
        app.show_interface as u64,
        app.show_interactions as u64,
        app.current_chain as u64,
        truecolor as u64,
        app.interface_computed as u64,
        app.appearance.revision,
        app.show_box as u64,
        c.target[0].to_bits(),
        c.target[1].to_bits(),
        c.target[2].to_bits(),
        app.render_options.hydrogens as u64,
        app.render_options.bond_scale.to_bits(),
        app.render_options.nucleotide_style as u64,
        app.render_options.high_quality as u64,
        app.hide_text as u64,
    ];
    let key = (
        key,
        app.render_options.materials.key(),
        [
            app.render_options.helix_width.to_bits(),
            app.render_options.sheet_width.to_bits(),
            app.render_options.surface_spacing.to_bits(),
            app.layers.revision,
            app.layers.base_visible as u64,
            app.render_options.quality as u64,
            app.render_options.ion_radius_scale.to_bits(),
            app.render_options.ligand_radius_scale.to_bits(),
            app.render_options.tube_radius_scale.to_bits(),
            app.render_options.silhouette.enabled as u64,
            u64::from(app.render_options.silhouette.width),
            app.render_options.silhouette.depth_jump.to_bits(),
            app.render_options.flat_colours as u64,
            app.render_options.brightness.to_bits(),
            app.render_options.axes.visible as u64,
            app.render_options.axes.position as u64,
        ],
        app.render_options.periodic_images.key(),
        [
            app.picker.protocol_type() as u64,
            u64::from(app.picker.font_size().0),
            u64::from(app.picker.font_size().1),
            (app.is_large && app.is_interacting()) as u64,
            u64::from(area.x),
            u64::from(area.y),
        ],
    );
    if cache.key != Some(key) || cache.buffer.is_none() {
        let rect = Rect::new(0, 0, area.width, area.height);
        // Take the cell buffer while the graphics path also borrows the cache.
        let mut buffer = cache.buffer.take().unwrap_or_else(|| Buffer::empty(rect));
        if buffer.area != rect {
            buffer.resize(rect);
        }
        buffer.reset();
        if app.render_mode == RenderMode::FullHD {
            let interactions = if app.show_interface && app.show_interactions {
                app.interface_analysis.interactions.as_slice()
            } else {
                &[]
            };
            render_fullhd_viewport(&mut buffer, rect, app, interactions, cache);
        } else {
            let fb = cache
                .framebuffer
                .get_or_insert_with(|| Framebuffer::new(1, 1));
            render_text_buffer(app, area, fb, &mut buffer, truecolor);
        }
        cache.buffer = Some(buffer);
        cache.key = Some(key);
        cache.rasterizations += 1;
    }
    if cache.capture_requested && app.render_mode == RenderMode::FullHD {
        let graphics = app.picker.protocol_type() != ProtocolType::Halfblocks
            && app.picker.font_size().0 > 0
            && app.picker.font_size().1 > 0;
        cache.recording_pixels = if graphics {
            cache.framebuffer.as_ref().map(|fb| {
                fb.to_rgb_image_with_background(
                    app.appearance
                        .background
                        .unwrap_or(crate::render::DEFAULT_BACKGROUND),
                )
            })
        } else {
            None
        };
    }
    let copy_start = std::time::Instant::now();
    let source = cache.buffer.as_ref().unwrap();
    let destination = frame.buffer_mut();
    for y in 0..area.height {
        let from = usize::from(y) * usize::from(area.width);
        let to = destination.index_of(area.x, area.y + y);
        let width = usize::from(area.width);
        destination.content[to..to + width].clone_from_slice(&source.content[from..from + width]);
    }
    cache.work_us[2] = copy_start.elapsed().as_micros();
}

fn render_text_buffer(
    app: &App,
    area: Rect,
    fb: &mut Framebuffer,
    buffer: &mut Buffer,
    truecolor: bool,
) {
    let interactions = if app.show_interface && app.show_interactions {
        app.interface_analysis.interactions.as_slice()
    } else {
        &[]
    };
    let scale = if app.render_mode == RenderMode::FineDots {
        1.5
    } else {
        1.0
    };
    let mut camera = app.camera.clone();
    camera.zoom *= scale;
    camera.pan_x *= scale;
    camera.pan_y *= scale;
    hd::render_hd_framebuffer_into(
        fb,
        &app.protein,
        &camera,
        &app.color_scheme,
        app.viz_mode,
        area.width as f64 * 2.0 * scale,
        area.height as f64 * 4.0 * scale,
        app.scene_mesh(),
        app.show_ligands,
        interactions,
        hd::RenderOptions {
            dither: true,
            axes: Default::default(),
            ..app.render_options
        },
    );
    if app.show_box
        && let Some(corners) = &app.box_geometry
    {
        app.render_options
            .periodic_images
            .draw_boxes(fb, &camera, corners);
    }
    let depth = (2.0 / app.camera.zoom.max(1e-6)) as f32;
    if app.render_mode == RenderMode::FineDots {
        crate::render::fine_dots::FineDots {
            framebuffer: fb,
            depth_window: depth,
            truecolor,
        }
        .render(buffer.area, buffer);
        if !app.hide_text {
            crate::render::axes::text(buffer, &app.camera, app.render_options.axes);
        }
        return;
    }
    let mut widget = if app.render_mode == RenderMode::Ascii {
        framebuffer_to_ascii_widget(fb, depth)
    } else if app.render_mode == RenderMode::Octant {
        framebuffer_to_octant_widget(fb, depth)
    } else if app.render_mode == RenderMode::Quadrant {
        framebuffer_to_blocks_widget(fb, depth)
    } else {
        framebuffer_to_braille_widget(fb, depth)
    };
    widget.truecolor = truecolor;
    widget.render(buffer.area, buffer);
    if !app.hide_text {
        crate::render::axes::text(buffer, &app.camera, app.render_options.axes);
    }
}

/// Render the FullHD viewport using graphics protocol (Sixel/Kitty/iTerm2) when
/// available, falling back to colored braille characters otherwise.
fn render_fullhd_viewport(
    buffer: &mut Buffer,
    area: Rect,
    app: &App,
    interactions: &[Interaction],
    cache: &mut TextViewportCache,
) {
    let proto = app.picker.protocol_type();
    let (font_w, font_h) = app.picker.font_size();

    // Determine framebuffer pixel dimensions.
    // With a true graphics protocol we render at full pixel resolution
    // (cols * font_width, rows * font_height).  For the colored braille
    // fallback we render at braille resolution: cols*2 wide, rows*4 tall.
    //
    // During interaction (auto-rotate), render at half resolution for the
    // graphics-protocol path. The terminal upscales via Kitty `c=/r=` params.
    // Even with parallel rasterization, half-res keeps frame rates smooth
    // on large structures.
    let is_graphics = proto != ProtocolType::Halfblocks && font_w > 0 && font_h > 0;
    let is_large = app.is_large;
    let scale = if is_graphics && is_large && app.is_interacting() {
        0.5
    } else {
        1.0
    };
    let (px_w, px_h) = if is_graphics {
        (
            area.width as f64 * font_w as f64 * scale,
            area.height as f64 * font_h as f64 * scale,
        )
    } else {
        (area.width as f64 * 2.0, area.height as f64 * 4.0)
    };

    // Rasterize the 3D scene into a software framebuffer.
    // When rendering at reduced resolution, scale camera zoom to match so the
    // protein fills the same relative area of the smaller buffer. Kitty's
    // c=/r= params then upscale the result to fill the full viewport.
    let mut cam = app.camera.clone();
    if scale < 1.0 {
        cam.zoom *= scale;
        cam.pan_x *= scale;
        cam.pan_y *= scale;
    }
    let raster_start = std::time::Instant::now();
    let mut fb = cache
        .framebuffer
        .take()
        .unwrap_or_else(|| Framebuffer::new(1, 1));
    hd::render_hd_framebuffer_into(
        &mut fb,
        &app.protein,
        &cam,
        &app.color_scheme,
        app.viz_mode,
        px_w,
        px_h,
        app.scene_mesh(),
        app.show_ligands,
        interactions,
        hd::RenderOptions {
            dither: !is_graphics,
            axes: if is_graphics && !app.hide_text {
                app.render_options.axes
            } else {
                Default::default()
            },
            ..app.render_options
        },
    );

    if app.show_box
        && let Some(corners) = &app.box_geometry
    {
        app.render_options
            .periodic_images
            .draw_boxes(&mut fb, &cam, corners);
    }

    cache.work_us[0] = raster_start.elapsed().as_micros();
    let encode_start = std::time::Instant::now();

    // If the terminal supports a real graphics protocol, convert the
    // framebuffer to an image and send it.
    if proto != ProtocolType::Halfblocks {
        if proto == ProtocolType::Kitty {
            // Use our custom zlib-compressed Kitty transmitter.
            // This is ~10-20x smaller than ratatui-image's raw RGBA path,
            // making FullHD viable over SSH.
            let dyn_img = DynamicImage::ImageRgb8(
                fb.to_rgb_image_with_background(
                    app.appearance
                        .background
                        .unwrap_or(crate::render::DEFAULT_BACKGROUND),
                ),
            );
            if let Some(widget) = KittyPngImage::new(&dyn_img, area) {
                widget.render(area, buffer);
                cache.work_us[1] = encode_start.elapsed().as_micros();
                cache.framebuffer = Some(fb);
                return;
            }
            // PNG encoding failed — fall through to braille.
        }

        // Sixel/iTerm2: use ratatui-image (no PNG option for Sixel).
        if proto != ProtocolType::Kitty {
            let dyn_img = DynamicImage::ImageRgb8(
                fb.to_rgb_image_with_background(
                    app.appearance
                        .background
                        .unwrap_or(crate::render::DEFAULT_BACKGROUND),
                ),
            );
            if let Ok(protocol) = app.picker.new_protocol(dyn_img, area, Resize::Fit(None)) {
                let widget = Image::new(&protocol);
                widget.render(area, buffer);
                cache.work_us[1] = encode_start.elapsed().as_micros();
                cache.framebuffer = Some(fb);
                return;
            }
            // Protocol error — fall through to braille.
        }
    }

    // Fallback: colored braille character rendering (always works).
    let widget = framebuffer_to_braille_widget(&fb, (2.0 / app.camera.zoom.max(1e-6)) as f32);
    widget.render(area, buffer);
    if !app.hide_text {
        crate::render::axes::text_at(buffer, area, &app.camera, app.render_options.axes);
    }
    cache.work_us[1] = encode_start.elapsed().as_micros();
    cache.framebuffer = Some(fb);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{AppConfig, VizMode};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    #[allow(deprecated)]
    fn pixel_cache_preserves_images_picking_and_recording_and_invalidates_scene_changes() {
        let mut picker = ratatui_image::picker::Picker::from_fontsize((6, 12));
        picker.set_protocol_type(ProtocolType::Kitty);
        let mut app = App::new(
            crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap(),
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::FullHD,
                viz_mode: VizMode::Cartoon,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            80,
            30,
            picker,
            true,
        );
        app.ribbon_mesh();
        let mut cache = TextViewportCache::default();
        let mut terminal = Terminal::new(TestBackend::new(80, 30)).unwrap();
        let area = Rect::new(2, 1, 76, 26);
        let mut draw = |app: &App, cache: &mut TextViewportCache, generation| {
            terminal
                .draw(|f| render_viewport_cached(f, area, app, cache, generation, true))
                .unwrap();
        };
        draw(&app, &mut cache, 0);
        let cells = cache.buffer.clone().unwrap();
        assert!(cells[(0, 0)].symbol().contains("a=T,U=1,f=32,o=z"));
        let allocation = cache.framebuffer.as_ref().unwrap().color.as_ptr();
        let pixels = cache.framebuffer.as_ref().unwrap().color.clone();
        app.show_help = true;
        draw(&app, &mut cache, 0);
        assert_eq!(cache.rasterizations, 1);
        assert_eq!(cache.buffer.as_ref().unwrap(), &cells);
        assert_eq!(
            cache.framebuffer.as_ref().unwrap().color.as_ptr(),
            allocation
        );
        assert!(cache.pick_key.is_some());
        // Recording can start on a previously cached, completely unchanged view.
        cache.capture_requested = true;
        draw(&app, &mut cache, 0);
        assert_eq!(cache.rasterizations, 1);
        assert_eq!(
            cache.recording_pixels.as_ref().unwrap().dimensions(),
            (456, 312)
        );
        assert_eq!(cache.framebuffer.as_ref().unwrap().color, pixels);
        app.camera.rot_y += 0.25;
        draw(&app, &mut cache, 0);
        assert_eq!(cache.rasterizations, 2);
        assert_ne!(cache.framebuffer.as_ref().unwrap().color, pixels);
        assert_eq!(
            cache.framebuffer.as_ref().unwrap().color.as_ptr(),
            allocation
        );
        draw(&app, &mut cache, 1);
        assert_eq!(cache.rasterizations, 3);
        app.render_options.brightness = 1.5;
        draw(&app, &mut cache, 1);
        assert_eq!(cache.rasterizations, 4);
        app.render_options.nucleotide_style = crate::render::nucleotides::Style::Stubs;
        draw(&app, &mut cache, 1);
        assert_eq!(cache.rasterizations, 5);
        app.picker = ratatui_image::picker::Picker::from_fontsize((8, 16));
        app.picker.set_protocol_type(ProtocolType::Kitty);
        draw(&app, &mut cache, 1);
        assert_eq!(cache.rasterizations, 6);
        assert_eq!(cache.framebuffer.as_ref().unwrap().width, 608);
        app.render_mode = RenderMode::Braille;
        draw(&app, &mut cache, 1);
        assert_eq!(cache.rasterizations, 7);
        assert!(
            cache
                .buffer
                .as_ref()
                .unwrap()
                .content
                .iter()
                .all(|cell| !cell.skip)
        );
        assert_eq!(cache.framebuffer.as_ref().unwrap().width, 152);
    }

    #[test]
    fn viewport_reuses_pixels_for_status_and_invalidates_changed_scenes() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut app = App::new(
            protein,
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: VizMode::Backbone,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            80,
            30,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        let mut cache = TextViewportCache::default();
        let mut terminal = Terminal::new(TestBackend::new(80, 30)).unwrap();
        let mut draw = |app: &App, cache: &mut TextViewportCache, generation, truecolor| {
            terminal
                .draw(|f| {
                    render_viewport_cached(
                        f,
                        Rect::new(2, 1, 76, 26),
                        app,
                        cache,
                        generation,
                        truecolor,
                    )
                })
                .unwrap();
        };
        draw(&app, &mut cache, 0, false);
        let pixels = cache.framebuffer.as_ref().unwrap().color.as_ptr();
        let buffer = cache.buffer.as_ref().unwrap().clone();
        app.show_help = true;
        draw(&app, &mut cache, 0, false);
        assert_eq!(cache.rasterizations, 1);
        assert_eq!(cache.buffer.as_ref().unwrap(), &buffer);
        app.camera.rot_y += 0.25;
        draw(&app, &mut cache, 0, false);
        assert_eq!(cache.rasterizations, 2);
        assert_ne!(cache.buffer.as_ref().unwrap(), &buffer);
        assert_eq!(cache.framebuffer.as_ref().unwrap().color.as_ptr(), pixels);
        draw(&app, &mut cache, 1, false);
        assert_eq!(cache.rasterizations, 3);
        app.cycle_chain_palette();
        draw(&app, &mut cache, 1, false);
        assert_eq!(cache.rasterizations, 4);
        draw(&app, &mut cache, 1, true);
        assert_eq!(cache.rasterizations, 5);
        app.render_mode = RenderMode::Quadrant;
        draw(&app, &mut cache, 1, true);
        assert_eq!(cache.rasterizations, 6);
        terminal
            .draw(|f| render_viewport_cached(f, Rect::new(1, 1, 60, 20), &app, &mut cache, 1, true))
            .unwrap();
        assert_eq!(cache.rasterizations, 7);
        assert_eq!(cache.buffer.as_ref().unwrap().area, Rect::new(0, 0, 60, 20));
        app.render_options.ion_radius_scale = 2.0;
        terminal
            .draw(|f| render_viewport_cached(f, Rect::new(1, 1, 60, 20), &app, &mut cache, 1, true))
            .unwrap();
        assert_eq!(cache.rasterizations, 8);
        app.render_options.ligand_radius_scale = 2.0;
        terminal
            .draw(|f| render_viewport_cached(f, Rect::new(1, 1, 60, 20), &app, &mut cache, 1, true))
            .unwrap();
        assert_eq!(cache.rasterizations, 9);
        app.set_colormap(crate::colours::Map::find("viridis"));
        terminal
            .draw(|f| render_viewport_cached(f, Rect::new(1, 1, 60, 20), &app, &mut cache, 1, true))
            .unwrap();
        assert_eq!(cache.rasterizations, 10);
        app.set_colormap(crate::colours::Map::find("viridis_r"));
        terminal
            .draw(|f| render_viewport_cached(f, Rect::new(1, 1, 60, 20), &app, &mut cache, 1, true))
            .unwrap();
        assert_eq!(cache.rasterizations, 11);
    }
}
