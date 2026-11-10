use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, ConnectionType};

/// Render the status bar showing current mode and info
pub fn render_statusbar(frame: &mut Frame, area: Rect, app: &App) {
    let chain_info = if let Some(chain) = app.protein.chains.get(app.current_chain) {
        format!("Chain {} ", chain.id)
    } else {
        "No chains ".to_string()
    };

    let chain_color = app
        .protein
        .chains
        .get(app.current_chain)
        .and_then(|c| {
            c.residues
                .first()
                .map(|r| app.color_scheme.residue_color(r, c))
        })
        .unwrap_or(Color::Cyan);
    let res_count = app.protein.residue_count();
    let render_mode_name = app.render_mode.name();

    let border_fill = (area.width as usize).saturating_sub(2);
    let status = Paragraph::new(Line::from(vec![
        Span::styled("\u{251c}", Style::default().fg(Color::DarkGray)),
        Span::styled(
            "\u{2500}".repeat(border_fill),
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled("\u{2524}", Style::default().fg(Color::DarkGray)),
    ]));
    if area.height > 1 {
        frame.render_widget(status, Rect::new(area.x, area.y, area.width, 1));
    }

    // Compact windows retain their status without spending a row on a divider.
    if area.height > 0 {
        let info_area = Rect::new(area.x, area.y + u16::from(area.height > 1), area.width, 1);
        // Build spans dynamically
        let mut spans = vec![
            Span::styled("\u{2502} ", Style::default().fg(Color::DarkGray)),
            Span::styled(&chain_info, Style::default().fg(chain_color)),
            Span::styled("\u{2502} ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{} res ", res_count),
                Style::default().fg(Color::White),
            ),
        ];

        if app.protein.chains.iter().any(|c| {
            matches!(
                c.molecule_type,
                crate::model::protein::MoleculeType::DNA | crate::model::protein::MoleculeType::RNA
            )
        }) {
            spans.push(Span::styled(
                format!(
                    "│ DNA/RNA: {} ",
                    app.render_options.nucleotide_style.label()
                ),
                Style::default().fg(Color::Cyan),
            ));
        }
        if app.protein.ligand_count() > 0 {
            spans.push(Span::styled(
                "\u{2502} ",
                Style::default().fg(Color::DarkGray),
            ));
            spans.push(Span::styled(
                format!(
                    "{} {} ",
                    app.protein.ligand_count(),
                    if app.protein.ligand_count() == 1 {
                        "ligand"
                    } else {
                        "ligands"
                    }
                ),
                Style::default().fg(Color::Rgb(255, 0, 255)),
            ));
        }

        let viz_label = app.viz_mode.name();

        spans.extend_from_slice(&[
            Span::styled("\u{2502} ", Style::default().fg(Color::DarkGray)),
            Span::styled(viz_label, Style::default().fg(Color::Green)),
            Span::styled(
                format!(" | Mesh: {}", app.render_options.quality.label()),
                Style::default().fg(Color::Cyan),
            ),
            Span::styled(" \u{2502} ", Style::default().fg(Color::DarkGray)),
            Span::styled(app.color_scheme.label(), Style::default().fg(Color::Yellow)),
            Span::styled(" \u{2502} ", Style::default().fg(Color::DarkGray)),
            Span::styled(render_mode_name, Style::default().fg(Color::Magenta)),
            Span::raw(" | spin: "),
            Span::styled(
                app.camera.auto_rotation_label(),
                Style::default().fg(Color::Cyan),
            ),
            Span::raw(format!(
                " {:.3} rad/s | rotation:{}",
                app.camera.rotation_speed,
                app.camera.rotation_frame.label()
            )),
            Span::raw(" "),
        ]);

        if app.show_box {
            spans.push(Span::raw(if app.box_geometry.is_some() {
                " | box:on"
            } else {
                " | box:n/a"
            }));
        }
        if app.follow_center {
            spans.push(Span::raw(" | center:follow"));
        }
        if app.interface_requested {
            spans.push(Span::raw(" | analysing frame..."));
        }
        if let Some(error) = &app.analysis_error {
            spans.push(Span::styled(
                format!(" | {error}"),
                Style::default().fg(Color::Yellow),
            ));
        }
        // Show SSH indicator
        if app.connection_type == ConnectionType::Ssh {
            spans.push(Span::styled(
                "\u{2502} ",
                Style::default().fg(Color::DarkGray),
            ));
            spans.push(Span::styled(
                "SSH",
                Style::default().fg(Color::Rgb(255, 165, 0)),
            ));
            spans.push(Span::raw(" "));
        }

        // Show SSH HD warning
        if app.ssh_hd_warning {
            spans.push(Span::styled(
                "\u{2502} ",
                Style::default().fg(Color::DarkGray),
            ));
            spans.push(Span::styled(
                "\u{26a0} Full HD over SSH may be slow",
                Style::default().fg(Color::Rgb(255, 200, 0)),
            ));
            spans.push(Span::raw(" "));
        }

        // Show interactions indicator
        if app.show_interface && app.show_interactions {
            spans.push(Span::styled(
                "\u{2502} ",
                Style::default().fg(Color::DarkGray),
            ));
            spans.push(Span::styled(
                "Interactions",
                Style::default().fg(Color::Cyan),
            ));
            spans.push(Span::raw(" "));
        }

        spans.push(Span::styled(
            format!(
                " H:{}",
                if app.render_options.hydrogens {
                    "on"
                } else {
                    "off"
                }
            ),
            Style::default().fg(Color::DarkGray),
        ));
        let info = Paragraph::new(Line::from(spans));
        frame.render_widget(info, info_area);
    }
}
