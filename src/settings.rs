//! Export settings stay in a small modal; local downloads are configured locally.
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use std::path::Path;

#[allow(clippy::too_many_arguments)]
pub fn render(
    frame: &mut Frame,
    directory: Option<&Path>,
    requested: bool,
    mouse_enabled: bool,
    selected: usize,
    keyboard_layout: crate::keybindings::KeyboardLayout,
    notice: &str,
    options: crate::render::hd::RenderOptions,
    backups: &crate::backup::Scheduler,
) {
    let silhouette = options.silhouette;
    let whole = frame.area();
    let width = whole.width.min(76);
    if width < 20 {
        return;
    }
    let lines = vec![
        Line::raw("Saved on the viewer host:"),
        Line::raw(
            directory
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "current folder".into()),
        ),
        Line::raw(""),
        Line::raw(format!(
            "{} Download folder (Enter: choose/change)",
            if selected == 0 { ">" } else { " " }
        )),
        Line::raw("The local companion opens setup on your computer."),
        Line::raw(if requested {
            "Setup requested. Choose a folder on your computer."
        } else {
            "Your choice is remembered; downloads start after a file is saved."
        }),
        Line::raw(""),
        Line::raw(format!(
            "{} Mouse capture: [{}] (Left/Right/Space: toggle)",
            if selected == 1 { ">" } else { " " },
            if mouse_enabled { "x" } else { " " }
        )),
        Line::raw(""),
        Line::raw(format!(
            "{} Keyboard layout: {} (Left/Right: change)",
            if selected == 2 { ">" } else { " " },
            keyboard_layout.label()
        )),
        Line::raw(""),
        Line::raw(format!(
            "{} Keyboard bindings (Enter/Right: edit / import / export)",
            if selected == 12 { ">" } else { " " }
        )),
        Line::raw(""),
        Line::raw(format!(
            "{} Search wildcards: {} (Left/Right: change)",
            if selected == 13 { ">" } else { " " },
            if crate::fuzzy::wildcards() {
                "on"
            } else {
                "literal"
            }
        )),
        Line::raw("Searches: * any characters, ? one; expressions keep MDAnalysis syntax."),
        Line::raw(""),
        Line::raw("Rendering"),
        Line::raw(format!(
            "{} Silhouette outlines: [{}] (Left/Right/Space: toggle)",
            if selected == 3 { ">" } else { " " },
            if silhouette.enabled { "x" } else { " " }
        )),
        Line::raw(format!(
            "{} Outline width: {} px (Left/Right)",
            if selected == 4 { ">" } else { " " },
            silhouette.width
        )),
        Line::raw(format!(
            "{} Outline depth jump: {:.3} (Left/Right)",
            if selected == 5 { ">" } else { " " },
            silhouette.depth_jump
        )),
        Line::raw(""),
        Line::raw(format!(
            "{} Flat colours: [{}] (Left/Right/Space: toggle)",
            if selected == 6 { ">" } else { " " },
            if options.flat_colours { "x" } else { " " }
        )),
        Line::raw(""),
        Line::raw("Session backup"),
        Line::raw(format!(
            "{} Automatic backup: [{}] (Left/Right/Space: toggle)",
            if selected == 7 { ">" } else { " " },
            if backups.settings.enabled { "x" } else { " " }
        )),
        Line::raw(format!(
            "{} Backup interval: {} min (Left/Right)",
            if selected == 8 { ">" } else { " " },
            backups.settings.minutes
        )),
        Line::raw(format!(
            "{} Back up now (Enter)",
            if selected == 9 { ">" } else { " " }
        )),
        Line::raw(backups.status.as_str()),
        Line::raw("One latest backup; S / Ctrl+O: load view; trajcli --backup: restore"),
        Line::raw(""),
        Line::raw("Orientation widget"),
        Line::raw(format!(
            "{} System axes: [{}] (Left/Right/Space; viewport Ctrl+A)",
            if selected == 10 { ">" } else { " " },
            if options.axes.visible { "x" } else { " " }
        )),
        Line::raw(format!(
            "{} Axes position: {} (Left/Right; Enter: find)",
            if selected == 11 { ">" } else { " " },
            options.axes.position.label()
        )),
        Line::raw("X red · Y yellow · Z blue; labels distinguish the axes too."),
        Line::raw(""),
        Line::raw("Arrow keys: pitch/yaw. Shift+Left/Right: roll. Ctrl+B: rotation frame."),
    ];
    let area = crate::ui::layout::content_panel(whole, width, lines.len() + 5);
    if area.height < 6 {
        return;
    }
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Viewer settings ")
        .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let line = lines
        .iter()
        .position(|line| line.to_string().starts_with("> "))
        .unwrap_or(0);
    let body = Rect::new(
        inner.x,
        inner.y,
        inner.width,
        inner.height.saturating_sub(3),
    );
    let scroll = line.saturating_sub(usize::from(body.height).saturating_sub(2));
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll as u16, 0)),
        body,
    );
    let footer = Rect::new(
        inner.x,
        body.bottom(),
        inner.width,
        inner.height - body.height,
    );
    frame.render_widget(
        Paragraph::new(vec![
            Line::raw(notice),
            Line::raw(""),
            Line::raw("Ctrl+F: find  Up/Down: field  Ctrl+S: save  Ctrl+R: reset  Esc: close"),
        ])
        .wrap(Wrap { trim: false }),
        footer,
    );
}

/// Semantic row IDs remain stable while related keyboard controls stay adjacent.
pub const ROWS: [usize; 14] = [0, 1, 2, 12, 13, 3, 4, 5, 6, 7, 8, 9, 10, 11];
pub fn step(row: usize, direction: isize) -> usize {
    let current = ROWS.iter().position(|&r| r == row).unwrap_or(0);
    ROWS[crate::ui::cycle_selection(current, ROWS.len(), direction)]
}

/// Arrows adjust choices and checkboxes; Space also toggles checkboxes.
pub fn edit_rendering(
    key: crossterm::event::KeyEvent,
    row: usize,
    options: &mut crate::render::hd::RenderOptions,
) {
    use crossterm::event::KeyCode;
    let s = &mut options.silhouette;
    match key.code {
        KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if row == 10 => {
            options.axes.visible = !options.axes.visible
        }
        KeyCode::Left | KeyCode::Right if row == 11 => {
            options.axes.position =
                options
                    .axes
                    .position
                    .step(if key.code == KeyCode::Right { 1 } else { -1 })
        }
        KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if row == 6 => {
            options.flat_colours = !options.flat_colours
        }
        KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if row == 3 => s.enabled = !s.enabled,
        KeyCode::Left | KeyCode::Right if row == 4 => {
            s.width = (i16::from(s.width) + if key.code == KeyCode::Right { 1 } else { -1 })
                .clamp(1, 6) as u8;
        }
        KeyCode::Left | KeyCode::Right if row == 5 => {
            s.depth_jump = (s.depth_jump
                + if key.code == KeyCode::Right {
                    0.01
                } else {
                    -0.01
                })
            .clamp(0.001, 1.0);
        }
        KeyCode::Char('r') => match row {
            3 => s.enabled = false,
            4 => s.width = 1,
            5 => s.depth_jump = 0.02,
            6 => options.flat_colours = false,
            10 => options.axes.visible = false,
            11 => options.axes.position = Default::default(),
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silhouette_controls_use_space_arrows_and_reset() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut options = crate::render::hd::RenderOptions::default();
        let k = |code| KeyEvent::new(code, KeyModifiers::NONE);
        edit_rendering(k(KeyCode::Char(' ')), 3, &mut options);
        assert!(options.silhouette.enabled);
        edit_rendering(k(KeyCode::Right), 4, &mut options);
        assert_eq!(options.silhouette.width, 2);
        edit_rendering(k(KeyCode::Left), 5, &mut options);
        assert_eq!(options.silhouette.depth_jump, 0.01);
        edit_rendering(k(KeyCode::Char('r')), 4, &mut options);
        assert_eq!(options.silhouette.width, 1);
        options.silhouette.validate().unwrap();
        edit_rendering(k(KeyCode::Char(' ')), 6, &mut options);
        assert!(options.flat_colours);
        edit_rendering(k(KeyCode::Char('r')), 6, &mut options);
        assert!(!options.flat_colours);
    }
}
