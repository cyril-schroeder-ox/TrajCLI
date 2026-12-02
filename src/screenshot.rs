//! Capture a frozen current scene at export resolution without changing the view.
use crate::{
    app::{App, RenderMode, VizMode},
    render::{hd, snapshot::validate_dimensions},
};
use anyhow::{Context, Result, ensure};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use image::{DynamicImage, ImageFormat, RgbaImage};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    widgets::{Block, Borders, Clear, Paragraph},
};
use std::{
    io::BufWriter,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
};

pub fn export_image(
    fb: &crate::render::framebuffer::Framebuffer,
    background: Option<[u8; 3]>,
    contrast: bool,
) -> RgbaImage {
    let mut image = fb.to_rgba_image();
    for p in image.pixels_mut() {
        if let Some(rgb) = background {
            let alpha = f64::from(p[3]) / 255.0;
            for c in 0..3 {
                p[c] = (f64::from(p[c]) * alpha + f64::from(rgb[c]) * (1.0 - alpha))
                    .clamp(0.0, 255.0) as u8;
            }
            p[3] = 255;
        } else if contrast {
            let rgb = [p[0], p[1], p[2]];
            let low = *rgb.iter().min().unwrap();
            let high = *rgb.iter().max().unwrap();
            if low >= 210 && high - low <= 16 {
                p[0] = 0;
                p[1] = 0;
                p[2] = 0;
            }
        }
    }
    image
}
pub(crate) struct Scene {
    protein: crate::model::protein::Protein,
    camera: crate::render::camera::Camera,
    colours: crate::render::color::ColorScheme,
    mode: crate::app::VizMode,
    ligands: bool,
    cell: Option<crate::periodic::BoxCorners>,
    interactions: Vec<crate::model::interface::Interaction>,
    render_options: hd::RenderOptions,
    source: [f64; 2],
    background: [u8; 3],
    layers: crate::layers::State,
    bond_cell: Option<crate::periodic::BoxCorners>,
}
impl Scene {
    pub(crate) fn preflight(
        app: &App,
        width: u32,
        height: u32,
        quality: crate::render::quality::Quality,
    ) -> anyhow::Result<()> {
        crate::resources::permit_retry();
        // Export tessellation can exceed the current terminal mesh, including
        // after a refused geometry rebuild. Estimate the requested detail,
        // rather than treating an empty/coarse live mesh as a cheap export.
        let budget = quality.triangle_budget() as u64;
        let triangles = if !app.layers.items.is_empty() || app.viz_mode == VizMode::Surface {
            budget
        } else if app.viz_mode.uses_mesh() {
            (app.protein.residue_count() as u64)
                .saturating_mul(512)
                .saturating_mul((quality.scale() * quality.scale()) as u64)
                .min(budget)
        } else {
            0
        };
        crate::resources::require_bytes(
            u64::from(width)
                .saturating_mul(u64::from(height))
                .saturating_mul(80)
                .saturating_add((app.protein.atom_count() as u64).saturating_mul(320))
                .saturating_add(triangles.saturating_mul(320)),
            "image/video export",
        )
    }
    pub(crate) fn capture(app: &App, area: Rect) -> Self {
        let (fw, fh) = app.picker.font_size();
        let graphics = app.render_mode == RenderMode::FullHD
            && app.picker.protocol_type() != ratatui_image::picker::ProtocolType::Halfblocks
            && fw > 0
            && fh > 0;
        let source = if graphics {
            [
                f64::from(area.width) * f64::from(fw),
                f64::from(area.height) * f64::from(fh),
            ]
        } else {
            [f64::from(area.width) * 2.0, f64::from(area.height) * 4.0]
        };
        Self {
            render_options: hd::RenderOptions {
                base_visible: app.layers.base_visible,
                ..app.render_options
            },
            layers: app.layers.clone(),
            bond_cell: app.box_geometry,
            protein: app.protein.clone(),
            camera: app.camera.clone(),
            colours: app.color_scheme.clone(),
            mode: app.viz_mode,
            ligands: app.show_ligands,
            cell: app.box_geometry.filter(|_| app.show_box),
            interactions: if app.show_interface && app.show_interactions {
                app.interface_analysis.interactions.clone()
            } else {
                Vec::new()
            },
            source,
            background: app
                .appearance
                .background
                .unwrap_or(crate::render::DEFAULT_BACKGROUND),
        }
    }
    pub(crate) fn with_quality(mut self, quality: crate::render::quality::Quality) -> Self {
        self.render_options.quality = quality;
        self
    }
    pub(crate) fn prepare(
        mut self,
        width: u32,
        height: u32,
        dither: bool,
    ) -> Result<PreparedScene> {
        ensure!(
            width > 0 && height > 0 && u64::from(width) * u64::from(height) <= 8_388_608,
            "Render dimensions exceed the 8 Mi-pixel budget"
        );
        self.colours.prepare(&self.protein);
        self.colours.prepare_groups(&self.protein, &self.layers);
        self.render_options.high_quality = true;
        let scale = (f64::from(width) / self.source[0].max(1.0))
            .min(f64::from(height) / self.source[1].max(1.0));
        self.camera.zoom *= scale;
        self.camera.pan_x *= scale;
        self.camera.pan_y *= scale;
        let slots = self
            .layers
            .items
            .iter()
            .filter(|l| {
                !l.material_only && l.visible && (l.inherit_material || l.material.opacity > 0.0)
            })
            .count()
            + 2;
        let share = self.render_options.quality.triangle_budget() / slots;
        ensure!(
            share >= 100,
            "Too many visible layers for the scene geometry budget"
        );
        let mesh = if self.layers.base_visible {
            crate::render::surface::scene_mesh_bounded(
                &self.protein,
                &self.colours,
                self.mode,
                self.render_options,
                self.ligands,
                share * 2,
            )?
        } else {
            Vec::new()
        };
        let cell = self
            .bond_cell
            .as_ref()
            .map(crate::periodic::Cell::from_corners)
            .transpose()?;
        let layers = self.layers.mesh_bounded(
            &self.protein,
            &self.colours,
            self.render_options,
            cell.as_ref(),
            share * (slots - 2),
            None,
        )?;
        self.render_options.dither = dither;
        Ok(PreparedScene {
            scene: self,
            mesh,
            layers,
            width,
            height,
            fb: crate::render::framebuffer::Framebuffer::new(1, 1),
        })
    }
    pub(crate) fn save(
        self,
        path: &Path,
        width: u32,
        height: u32,
        transparent: bool,
        replace: bool,
    ) -> Result<()> {
        validate_dimensions(width, height)?;
        let mut scene = self.prepare(width, height, false)?;
        let camera = scene.camera();
        let background = scene.background();
        let fb = scene.render(&camera);
        let image = DynamicImage::ImageRgba8(export_image(
            fb,
            if transparent { None } else { Some(background) },
            transparent,
        ));
        save_image(path, &image, replace)
    }
}

/// Frozen atom data and geometry; only projection/rasterization changes per turn.
pub(crate) struct PreparedScene {
    scene: Scene,
    mesh: Vec<crate::render::ribbon::RibbonTriangle>,
    layers: Vec<crate::render::ribbon::RibbonTriangle>,
    width: u32,
    height: u32,
    fb: crate::render::framebuffer::Framebuffer,
}
impl PreparedScene {
    pub(crate) fn camera(&self) -> crate::render::camera::Camera {
        self.scene.camera.clone()
    }
    pub(crate) fn background(&self) -> [u8; 3] {
        self.scene.background
    }
    pub(crate) fn render(
        &mut self,
        camera: &crate::render::camera::Camera,
    ) -> &crate::render::framebuffer::Framebuffer {
        let s = &self.scene;
        hd::render_hd_framebuffer_into(
            &mut self.fb,
            &s.protein,
            camera,
            &s.colours,
            s.mode,
            f64::from(self.width),
            f64::from(self.height),
            crate::render::mesh::MeshView {
                batches: [&self.mesh, &self.layers, &[]],
            },
            s.ligands,
            &s.interactions,
            s.render_options,
        );
        if let Some(corners) = s.cell {
            crate::periodic::draw(&mut self.fb, camera, &corners, [150, 170, 190]);
        }
        &self.fb
    }
}

struct Menu {
    row: usize,
    path: String,
    cursor: crate::text_input::Cursor,
    transparent: bool,
    preset: usize,
    style: crate::exports::Style,
    quality: crate::render::quality::Quality,
    message: String,
    confirm: Option<crate::exports::ReplacePrompt>,
}
#[derive(Default)]
pub struct Capture {
    finder: Option<crate::fuzzy::Finder>,
    completed: bool,
    directory: Option<PathBuf>,
    style: Option<crate::exports::Style>,
    menu: Option<Menu>,
    worker: Option<Receiver<Result<String>>>,
    pub notice: String,
}
impl Capture {
    pub fn new(directory: Option<PathBuf>, style: crate::exports::Style) -> Self {
        Self {
            directory,
            style: Some(style),
            ..Self::default()
        }
    }

    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub fn is_open(&self) -> bool {
        self.menu.is_some()
    }
    pub fn open(&mut self, quality: crate::render::quality::Quality) {
        if self.menu.is_none() {
            if self.worker.is_none() {
                self.notice.clear();
            }
            self.menu = Some(Menu {
                cursor: Default::default(),
                row: 0,
                path: String::new(),
                transparent: false,
                preset: 0,
                quality,
                style: self.style.unwrap_or(crate::exports::Style::Pixels),
                message: if self.worker.is_some() {
                    "PNG export running... Esc: close (export continues)".into()
                } else {
                    String::new()
                },
                confirm: None,
            });
        }
    }
    pub fn dismiss(&mut self) {
        self.menu = None;
        self.finder = None;
    }
    pub fn set_directory(&mut self, directory: Option<PathBuf>) {
        self.directory = directory;
    }
    pub fn text_entry(&self) -> bool {
        self.finder.is_some()
            || self
                .menu
                .as_ref()
                .is_some_and(|m| m.row == 0 && m.confirm.is_none() && self.worker.is_none())
    }
    pub fn poll(&mut self) -> bool {
        let result = match self.worker.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => result,
            Some(Err(TryRecvError::Disconnected)) => {
                Err(anyhow::anyhow!("Screenshot worker stopped before saving"))
            }
            _ => return false,
        };
        self.worker = None;
        self.completed |= result.is_ok();
        self.notice = match result {
            Ok(s) => s,
            Err(e) => format!("{e:#}"),
        };
        if let Some(menu) = self.menu.as_mut() {
            menu.message = self.notice.clone();
        }
        true
    }
    pub fn take_completed(&mut self) -> bool {
        std::mem::take(&mut self.completed)
    }
    pub fn handle(
        &mut self,
        key: KeyEvent,
        app: &App,
        area: Rect,
        cache: &crate::ui::viewport::TextViewportCache,
    ) -> bool {
        let Some(menu) = self.menu.as_mut() else {
            return false;
        };
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(row) = choice {
                    menu.row = row;
                }
                self.finder = None;
            }
            return true;
        }
        if self.worker.is_none() && menu.confirm.is_none() && crate::shortcuts::ctrl(key, 'f') {
            self.finder = Some(crate::fuzzy::Finder::new(
                "PNG options",
                [
                    "PNG path",
                    "Resolution",
                    "Mesh quality",
                    "Appearance",
                    "Transparent background",
                ]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            ));
            return true;
        }
        if self.worker.is_some() {
            if key.code == KeyCode::Esc {
                self.menu = None;
                self.notice = "PNG export continues in background".into();
            }
            return true;
        }
        let mut approved = None;
        let mut key = crate::shortcuts::form_key(key);
        if let Some(confirm) = menu.confirm.as_mut() {
            match confirm.handle(key) {
                None => return true,
                Some(false) => {
                    menu.confirm = None;
                    menu.message = "Existing file kept.".into();
                    return true;
                }
                Some(true) => {
                    approved = Some(confirm.path.clone());
                    menu.confirm = None;
                    key.code = KeyCode::Enter;
                }
            }
        } else if key.code == KeyCode::Esc {
            self.menu = None;
            return true;
        }
        if menu.row == 0
            && menu.confirm.is_none()
            && menu
                .cursor
                .handle(&mut menu.path, key, 4096, |_| true)
                .is_some()
        {
            return true;
        }
        match key.code {
            KeyCode::Down => menu.row = crate::ui::cycle_selection(menu.row, 5, 1),
            KeyCode::Up => menu.row = crate::ui::cycle_selection(menu.row, 5, -1),
            KeyCode::Char('q') if crate::shortcuts::ctrl(key, 'q') => {
                menu.quality = menu.quality.next()
            }
            KeyCode::Char('u') if crate::shortcuts::ctrl(key, 'u') && menu.row == 0 => {
                menu.path.clear()
            }
            KeyCode::Char('r') if crate::shortcuts::ctrl(key, 'r') => match menu.row {
                0 => {}
                1 => menu.preset = 0,
                2 => menu.quality = Default::default(),
                3 => {
                    menu.style = crate::exports::Style::Pixels;
                    self.style = Some(menu.style);
                }
                _ => menu.transparent = false,
            },
            KeyCode::Left | KeyCode::Right if (1..=4).contains(&menu.row) => {
                let direction = if key.code == KeyCode::Left { -1 } else { 1 };
                match menu.row {
                    1 => menu.preset = crate::ui::cycle_selection(menu.preset, 3, direction),
                    2 => {
                        menu.quality = if direction > 0 {
                            menu.quality.next()
                        } else {
                            menu.quality.next().next()
                        }
                    }
                    3 => {
                        menu.style = menu.style.other();
                        self.style = Some(menu.style);
                    }
                    _ => menu.transparent = !menu.transparent,
                }
            }
            KeyCode::Char(' ') if menu.row == 4 => menu.transparent = !menu.transparent,
            KeyCode::Backspace if menu.row == 0 => {
                menu.path.pop();
            }
            KeyCode::Enter => {
                let path = menu.path.trim();
                if path.is_empty() {
                    menu.message = "Enter a file name or full path".into();
                    return true;
                }
                let expanded = match crate::exports::path(path, self.directory.as_deref()) {
                    Ok(path) => path,
                    Err(error) => {
                        menu.message = error.to_string();
                        return true;
                    }
                };
                let path = if expanded.extension().is_none() {
                    expanded.with_extension("png")
                } else {
                    expanded
                };
                if !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("png"))
                {
                    menu.message = "Use a .png file name".into();
                    return true;
                }
                let replace = approved.as_ref() == Some(&path);
                if path.exists() && !replace {
                    menu.confirm = Some(crate::exports::ReplacePrompt::new(path));
                    return true;
                }
                let (width, height) = [(1920, 1080), (2560, 1440), (3840, 2160)][menu.preset];
                let transparent = menu.transparent;
                if menu.style == crate::exports::Style::Viewport
                    && u64::from(area.width) * u64::from(area.height) * 128 > 8_388_608
                {
                    menu.message = "Viewport exceeds the export pixel limit; resize the terminal or choose pixels".into();
                    return true;
                }
                if let Err(error) = Scene::preflight(app, width, height, menu.quality) {
                    menu.message = error.to_string();
                    return true;
                }
                let mut scene = Scene::capture(app, area);
                scene.render_options.quality = menu.quality;
                let viewport = if menu.style == crate::exports::Style::Viewport {
                    if app.render_mode != RenderMode::FullHD {
                        cache.recording_cells().map(|cells| {
                            crate::recording::text_image(
                                cells,
                                app.appearance.background,
                                transparent,
                            )
                        })
                    } else {
                        Some(
                            render_current_pixels(
                                app,
                                area,
                                u32::from(area.width) * 8,
                                u32::from(area.height) * 16,
                                transparent,
                            )
                            .into_rgba8(),
                        )
                    }
                } else {
                    None
                };
                let (tx, rx) = mpsc::channel();
                self.worker = Some(rx);
                menu.message = "Rendering PNG... Esc: close (export continues)".into();
                std::thread::spawn(move || {
                    let result = if let Some(image) = viewport {
                        save_viewport(image, &path, width, height, transparent, replace)
                    } else {
                        scene.save(&path, width, height, transparent, replace)
                    }
                    .map(|()| format!("Saved {} ({width}x{height})", path.display()));
                    let _ = tx.send(result);
                });
            }
            KeyCode::Char(c)
                if !c.is_control()
                    && !key.modifiers.intersects(
                        KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                    )
                    && menu.row == 0
                    && menu.path.len() < 4096 =>
            {
                menu.path.push(c)
            }
            _ => {}
        }
        true
    }
    pub fn render(&self, frame: &mut Frame) {
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        let Some(menu) = &self.menu else {
            return;
        };
        let whole = frame.area();
        let w = 100.min(whole.width);
        let h = 21.min(whole.height);
        if w < 20 || h < 8 {
            return;
        }
        let area = crate::ui::layout::right_panel(whole, w, h);
        frame.render_widget(Clear, area);
        let resolution = ["1920x1080", "2560x1440", "3840x2160"][menu.preset];
        let text = format!(
            "Current frame, camera, colours and visible species\n\n{} PNG path: {}_\n\n{} Resolution: {resolution}\n{} Mesh quality: {} (Ctrl+Q)\n\n{} Appearance: {}\n{} Transparent: {}\n\nWhite/light grey geometry becomes black for transparency.\n\nUp/Down: field   Left/Right: choice/checkbox   Space: checkbox   Ctrl+U: clear path\nEnter: capture   Ctrl+R: reset field   Esc: close\n{}",
            if menu.row == 0 { ">" } else { " " },
            menu.path,
            if menu.row == 1 { ">" } else { " " },
            if menu.row == 2 { ">" } else { " " },
            menu.quality.label(),
            if menu.row == 3 { ">" } else { " " },
            menu.style.label(),
            if menu.row == 4 { ">" } else { " " },
            if menu.transparent { "yes" } else { "no" },
            menu.confirm
                .as_ref()
                .map(|c| c.text())
                .unwrap_or(&menu.message)
        );
        let text = if menu.row == 0 && menu.confirm.is_none() {
            menu.cursor
                .decorate(&text, "PNG path: ", &menu.path, w.saturating_sub(2))
        } else {
            ratatui::text::Text::raw(text)
        };
        frame.render_widget(
            Paragraph::new(text)
                .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title(" High-resolution screenshot · Ctrl+Y: coordinates "),
                ),
            area,
        );
    }
}

fn save_image(path: &Path, image: &DynamicImage, replace: bool) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp =
        tempfile::NamedTempFile::new_in(parent).context("Create PNG beside destination")?;
    {
        let mut writer = BufWriter::new(temp.as_file_mut());
        image.write_to(&mut writer, ImageFormat::Png)?;
        std::io::Write::flush(&mut writer)?;
    }
    crate::exports::commit(temp, path, replace)?;
    Ok(())
}
pub(crate) fn save_viewport(
    image: RgbaImage,
    path: &Path,
    width: u32,
    height: u32,
    transparent: bool,
    replace: bool,
) -> Result<()> {
    let image = DynamicImage::ImageRgba8(image)
        .resize(width, height, image::imageops::FilterType::Nearest)
        .into_rgba8();
    let mut canvas = RgbaImage::from_pixel(
        width,
        height,
        image::Rgba(if transparent {
            [0, 0, 0, 0]
        } else {
            [16, 24, 32, 255]
        }),
    );
    image::imageops::overlay(
        &mut canvas,
        &image,
        i64::from((width - image.width()) / 2),
        i64::from((height - image.height()) / 2),
    );
    save_image(path, &DynamicImage::ImageRgba8(canvas), replace)
}

/// Borrow the current scene for optional pixel video capture; no topology copies.
pub fn render_current_pixels(
    app: &App,
    area: Rect,
    width: u32,
    height: u32,
    transparent: bool,
) -> DynamicImage {
    render_current_pixels_into(
        &mut crate::render::framebuffer::Framebuffer::new(1, 1),
        app,
        area,
        width,
        height,
        transparent,
    )
}
pub fn render_current_pixels_into(
    fb: &mut crate::render::framebuffer::Framebuffer,
    app: &App,
    area: Rect,
    width: u32,
    height: u32,
    transparent: bool,
) -> DynamicImage {
    let mut camera = app.camera.clone();
    let (fw, fh) = app.picker.font_size();
    let graphics = app.render_mode == RenderMode::FullHD
        && app.picker.protocol_type() != ratatui_image::picker::ProtocolType::Halfblocks
        && fw > 0
        && fh > 0;
    let source = if graphics {
        [
            f64::from(area.width) * f64::from(fw),
            f64::from(area.height) * f64::from(fh),
        ]
    } else {
        [f64::from(area.width) * 2.0, f64::from(area.height) * 4.0]
    };
    let scale = (f64::from(width) / source[0].max(1.0)).min(f64::from(height) / source[1].max(1.0));
    camera.zoom *= scale;
    camera.pan_x *= scale;
    camera.pan_y *= scale;
    let interactions = if app.show_interface && app.show_interactions {
        app.interface_analysis.interactions.as_slice()
    } else {
        &[]
    };
    hd::render_hd_framebuffer_into(
        fb,
        &app.protein,
        &camera,
        &app.color_scheme,
        app.viz_mode,
        f64::from(width),
        f64::from(height),
        app.scene_mesh(),
        app.show_ligands,
        interactions,
        app.render_options,
    );
    if let Some(corners) = app.box_geometry.filter(|_| app.show_box) {
        crate::periodic::draw(fb, &camera, &corners, [150, 170, 190]);
    }
    DynamicImage::ImageRgba8(export_image(
        fb,
        if transparent {
            None
        } else {
            Some(
                app.appearance
                    .background
                    .unwrap_or(crate::render::DEFAULT_BACKGROUND),
            )
        },
        transparent,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escape_closes_pending_png_and_worker_failure_does_not_trap_input() {
        let app = App::new(
            crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap(),
            crate::app::AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: crate::app::VizMode::Cartoon,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            80,
            24,
            ratatui_image::picker::Picker::halfblocks(),
            false,
        );
        let cache = crate::ui::viewport::TextViewportCache::default();
        let mut capture = Capture::default();
        capture.open(Default::default());
        let (tx, rx) = mpsc::channel();
        capture.worker = Some(rx);
        assert!(capture.handle(
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            &app,
            Rect::default(),
            &cache
        ));
        assert!(!capture.is_open());
        assert!(capture.busy());
        assert!(!capture.handle(
            KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE),
            &app,
            Rect::default(),
            &cache
        ));
        drop(tx);
        assert!(capture.poll());
        assert!(!capture.busy());
        assert!(capture.notice.contains("worker stopped"));
        capture.open(Default::default());
        assert!(capture.is_open());
    }
    #[test]
    fn transparent_export_keeps_black_geometry_and_recolours_white_without_erasing_colours() {
        let mut fb = crate::render::framebuffer::Framebuffer::new(4, 1);
        fb.color = vec![[255, 255, 255], [0, 0, 0], [220, 30, 90], [0, 0, 0]];
        fb.depth = vec![0.0, 0.0, 0.0, f32::INFINITY];
        let image = export_image(&fb, None, true);
        assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0, 255]);
        assert_eq!(image.get_pixel(1, 0).0, [0, 0, 0, 255]);
        assert_eq!(image.get_pixel(2, 0).0, [220, 30, 90, 255]);
        assert_eq!(image.get_pixel(3, 0)[3], 0);
        let opaque = export_image(&fb, Some([20, 40, 60]), false);
        assert_eq!(opaque.get_pixel(3, 0).0, [20, 40, 60, 255]);
        assert_eq!(opaque.get_pixel(0, 0).0, [255, 255, 255, 255]);
    }
}
