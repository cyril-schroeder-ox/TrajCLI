//! Drag reporting by default; hover is enabled only by the explicit picking tool.
use crate::app::App;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use std::io::{self, Write};
pub fn capture(enabled: bool) -> io::Result<()> {
    capture_mode(enabled, false)
}
pub fn capture_mode(enabled: bool, hover: bool) -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(if enabled && hover {
        b"\x1b[?1002l\x1b[?1003h\x1b[?1006h"
    } else if enabled {
        b"\x1b[?1003l\x1b[?1002h\x1b[?1006h"
    } else {
        b"\x1b[?1003l\x1b[?1002l\x1b[?1006l"
    })?;
    output.flush()
}
#[derive(Default)]
pub struct Drag {
    last: Option<(MouseButton, u16, u16)>,
}
impl Drag {
    pub fn reset(&mut self) {
        self.last = None;
    }
    pub fn handle(
        &mut self,
        event: MouseEvent,
        area: Rect,
        scale: [f64; 2],
        app: &mut App,
    ) -> bool {
        if matches!(event.kind, MouseEventKind::Up(_)) {
            self.reset();
            return false;
        }
        if !area.contains(Position::new(event.column, event.row)) {
            self.reset();
            return false;
        }
        match event.kind {
            MouseEventKind::Down(button) => self.last = Some((button, event.column, event.row)),
            MouseEventKind::Drag(button) => {
                if let Some((old, x, y)) = self.last
                    && old == button
                {
                    let dx = f64::from(event.column) - f64::from(x);
                    let dy = f64::from(event.row) - f64::from(y);
                    match button {
                        MouseButton::Left => {
                            use crate::render::camera::RotationAxis;
                            app.camera.rotate_by(
                                RotationAxis::Y,
                                dx / f64::from(area.width.max(1)) * std::f64::consts::PI * 1.5,
                            );
                            app.camera.rotate_by(
                                RotationAxis::X,
                                -dy / f64::from(area.height.max(1)) * std::f64::consts::PI * 1.5,
                            );
                        }
                        MouseButton::Right | MouseButton::Middle => {
                            app.camera.pan_x += dx * scale[0];
                            app.camera.pan_y -= dy * scale[1];
                            app.follow_center = false;
                        }
                    }
                    self.last = Some((button, event.column, event.row));
                    return dx != 0.0 || dy != 0.0;
                }
            }
            MouseEventKind::ScrollUp => {
                app.camera.zoom = (app.camera.zoom * 1.1).clamp(1e-6, 1e6);
                return true;
            }
            MouseEventKind::ScrollDown => {
                app.camera.zoom = (app.camera.zoom / 1.1).clamp(1e-6, 1e6);
                return true;
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{AppConfig, RenderMode, VizMode};
    use crossterm::event::KeyModifiers;
    #[test]
    fn front_surface_follows_click_drag_in_all_directions() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut app = App::new(
            protein,
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: VizMode::Cartoon,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            120,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        let area = Rect::new(0, 0, 120, 36);
        for projection in [
            crate::render::camera::Projection::Orthographic,
            crate::render::camera::Projection::Perspective,
        ] {
            for (dx, dy) in [
                (4i16, 0i16),
                (-4, 0),
                (0, 3),
                (0, -3),
                (4, 3),
                (4, -3),
                (-4, 3),
                (-4, -3),
            ] {
                app.camera = crate::render::camera::Camera::default();
                app.camera.projection = projection;
                // The renderer's near surface is negative camera Z. Assert on
                // projected screen motion, not the internal Euler-angle signs.
                let before = app.camera.projection_cache().project(0., 0., -10.);
                let mut drag = Drag::default();
                let event = |kind, column, row| MouseEvent {
                    kind,
                    column,
                    row,
                    modifiers: KeyModifiers::NONE,
                };
                drag.handle(
                    event(MouseEventKind::Down(MouseButton::Left), 60, 18),
                    area,
                    [2., 4.],
                    &mut app,
                );
                drag.handle(
                    event(
                        MouseEventKind::Drag(MouseButton::Left),
                        (60 + dx) as u16,
                        (18 + dy) as u16,
                    ),
                    area,
                    [2., 4.],
                    &mut app,
                );
                let after = app.camera.projection_cache().project(0., 0., -10.);
                if dx != 0 {
                    assert!(
                        (after.x - before.x) * f64::from(dx) > 0.,
                        "horizontal drag reversed: {projection:?} {dx},{dy}"
                    );
                }
                if dy != 0 {
                    assert!(
                        (before.y - after.y) * f64::from(dy) > 0.,
                        "vertical drag reversed: {projection:?} {dx},{dy}"
                    );
                }
            }
        }
    }

    #[test]
    fn drag_rotate_pan_zoom_and_outside_events_preserve_molecular_coordinates() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let x = protein.chains[0].residues[0].atoms[0].x;
        let mut app = App::new(
            protein,
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: VizMode::Cartoon,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            120,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        let area = Rect::new(0, 1, 120, 36);
        let mut drag = Drag::default();
        let event = |kind, column, row| MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        };
        drag.handle(
            event(MouseEventKind::Down(MouseButton::Left), 10, 10),
            area,
            [2.0, 4.0],
            &mut app,
        );
        assert!(drag.handle(
            event(MouseEventKind::Drag(MouseButton::Left), 20, 15),
            area,
            [2.0, 4.0],
            &mut app
        ));
        assert_ne!(app.camera.rot_x, 0.0);
        assert_ne!(app.camera.rot_y, 0.0);
        drag.handle(
            event(MouseEventKind::Up(MouseButton::Left), 20, 15),
            area,
            [2.0, 4.0],
            &mut app,
        );
        app.follow_center = true;
        drag.handle(
            event(MouseEventKind::Down(MouseButton::Right), 10, 10),
            area,
            [2.0, 4.0],
            &mut app,
        );
        drag.handle(
            event(MouseEventKind::Drag(MouseButton::Right), 15, 12),
            area,
            [2.0, 4.0],
            &mut app,
        );
        assert_eq!(app.camera.pan_x, 10.0);
        assert_eq!(app.camera.pan_y, -8.0);
        assert!(!app.follow_center);
        let zoom = app.camera.zoom;
        drag.handle(
            event(MouseEventKind::ScrollUp, 20, 15),
            area,
            [2.0, 4.0],
            &mut app,
        );
        assert!(app.camera.zoom > zoom);
        assert!(!drag.handle(
            event(MouseEventKind::ScrollUp, 200, 200),
            area,
            [2.0, 4.0],
            &mut app
        ));
        assert_eq!(app.protein.chains[0].residues[0].atoms[0].x, x);
    }
}
