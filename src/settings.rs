//! Export settings stay in a small modal; local downloads are configured locally.
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use std::path::Path;

pub fn render(
    frame: &mut Frame,
    directory: Option<&Path>,
    requested: bool,
    mouse_enabled: bool,
    selected: usize,
    keyboard_layout: crate::keybindings::KeyboardLayout,
    notice: &str,
) {
    let whole = frame.area();
    let width = whole.width.min(76);
    let height = whole.height.min(19);
    if width < 20 || height < 6 {
        return;
    }
    let area = Rect::new(
        whole.x + (whole.width - width) / 2,
        whole.y + (whole.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Export settings ")
        .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
    let inner = block.inner(area);
    frame.render_widget(block, area);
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
            "{} Mouse capture: [{}] (Space: toggle)",
            if selected == 1 { ">" } else { " " },
            if mouse_enabled { "x" } else { " " }
        )),
        Line::raw(""),
        Line::raw(format!(
            "{} Keyboard layout: {} (Left/Right: change)",
            if selected == 2 { ">" } else { " " },
            keyboard_layout.label()
        )),
        Line::raw("English: chains [ / ], zoom + / -; Swiss: chains j / k, zoom y / x"),
        Line::raw(notice),
        Line::raw("Up/Down: field   Esc: close   --export-dir: viewer folder"),
    ];
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}
