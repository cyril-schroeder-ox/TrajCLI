use crate::keybindings::KeyBindings;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    widgets::{Clear, Paragraph},
};

pub fn render_configured_help(frame: &mut Frame, bindings: &KeyBindings, scroll: &mut u16) {
    let whole = frame.area();
    if whole.height < 4 {
        return;
    }
    frame.render_widget(Clear, whole);
    frame.render_widget(
        Paragraph::new("ProteinView controls - grouped by task")
            .style(Style::default().fg(Color::Cyan)),
        Rect::new(whole.x, whole.y, whole.width, 1),
    );
    let body = Rect::new(
        whole.x,
        whole.y + 2,
        whole.width,
        whole.height.saturating_sub(3),
    );
    let lines = bindings.help_groups(whole.width);
    *scroll = (*scroll).min(
        lines
            .len()
            .saturating_sub(usize::from(body.height))
            .min(u16::MAX as usize) as u16,
    );
    frame.render_widget(Paragraph::new(lines).scroll((*scroll, 0)), body);
    let footer = format!(
        "Up/Down or PgUp/PgDn: scroll | {} / Esc: close | {}: quit | remap with --bind action=keys",
        bindings.label("help"),
        bindings.label("quit")
    );
    frame.render_widget(
        Paragraph::new(footer),
        Rect::new(whole.x, whole.bottom() - 1, whole.width, 1),
    );
}
