//! Export settings stay in a small modal; local downloads are configured locally.
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use std::path::Path;

pub fn render(frame: &mut Frame, directory: Option<&Path>, requested: bool, mouse_enabled: bool) {
    let whole = frame.area();
    let width = whole.width.min(76);
    let height = whole.height.min(15);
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
        Line::raw("Enter: choose/change the local download folder"),
        Line::raw("The local companion opens setup on your computer."),
        Line::raw(if requested {
            "Setup requested. Choose a folder on your computer."
        } else {
            "Your choice is remembered; downloads start after a file is saved."
        }),
        Line::raw(""),
        Line::raw(format!(
            "m: mouse capture {} (Q also toggles it outside menus)",
            if mouse_enabled { "on" } else { "off" }
        )),
        Line::raw("Esc/D: close. Override the viewer folder with --export-dir."),
    ];
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}
