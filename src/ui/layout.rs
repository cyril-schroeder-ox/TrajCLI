//! Reserve visible rows for controls before assigning the remaining viewport.
use ratatui::layout::{Constraint, Direction, Layout, Rect};

/// Consistent right-hand controls, retaining the header when space permits.
/// Rendering and mouse hit-testing must use the same rectangle.
pub fn right_panel(whole: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(whole.width);
    let height = height.min(whole.height);
    Rect::new(
        whole.right() - width,
        whole.y + u16::from(height < whole.height),
        width,
        height,
    )
}

/// Fit a scrollable menu to its contents, using all available viewport rows
/// for long lists while keeping the header, status banner and controls visible.
pub fn content_panel(whole: Rect, width: u16, rows: usize) -> Rect {
    let pieces = screen(whole);
    let top = pieces[0].bottom();
    let available = pieces[2].y.saturating_sub(top);
    let width = width.min(whole.width);
    Rect::new(
        whole.right() - width,
        top,
        width,
        available.min(u16::try_from(rows).unwrap_or(u16::MAX)),
    )
}

pub fn screen(area: Rect) -> [Rect; 4] {
    let header = u16::from(area.height >= 3);
    let hints = u16::from(area.height >= 2);
    let status = if area.height >= 7 {
        2
    } else {
        u16::from(area.height > 0)
    };
    let pieces = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header),
            Constraint::Fill(1),
            Constraint::Length(status),
            Constraint::Length(hints),
        ])
        .split(area);
    [pieces[0], pieces[1], pieces[2], pieces[3]]
}

/// The molecule uses the entire terminal when the interface text is hidden.
pub fn screen_mode(area: Rect, hide_text: bool) -> [Rect; 4] {
    if hide_text {
        [Rect::default(), area, Rect::default(), Rect::default()]
    } else {
        screen(area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_panels_shrink_and_expand_without_covering_the_banner() {
        for height in [0, 1, 2, 3, 8, 24, 49, 69] {
            let whole = Rect::new(3, 5, 120, height);
            let pieces = screen(whole);
            for rows in [0, 8, 20, 1000] {
                let panel = content_panel(whole, 76, rows);
                assert_eq!(panel.right(), whole.right());
                assert_eq!(panel.y, pieces[0].bottom());
                assert!(panel.bottom() <= pieces[2].y);
                assert_eq!(
                    usize::from(panel.height),
                    rows.min(usize::from(pieces[2].y - panel.y))
                );
            }
        }
    }

    #[test]
    fn controls_stay_right_aligned_and_inside_offset_or_tiny_screens() {
        for width in [0, 1, 40, 80, 207] {
            for height in [0, 1, 8, 24, 49] {
                let whole = Rect::new(3, 5, width, height);
                for (w, h) in [(76, 29), (84, 36), (90, 26), (100, 45)] {
                    let area = right_panel(whole, w, h);
                    assert_eq!(area.right(), whole.right());
                    assert!(area.x >= whole.x && area.y >= whole.y);
                    assert!(area.bottom() <= whole.bottom());
                    assert_eq!(area.y, whole.y + u16::from(area.height < height));
                }
            }
        }
    }

    #[test]
    fn shrinking_and_growing_keeps_chrome_inside_the_terminal() {
        for width in [1, 40, 80, 207] {
            for height in [0, 1, 2, 3, 4, 6, 7, 24, 49] {
                let area = Rect::new(0, 0, width, height);
                let pieces = screen(area);
                assert_eq!(pieces.iter().map(|p| p.height).sum::<u16>(), height);
                for part in pieces {
                    assert!(part.right() <= area.right());
                    assert!(part.bottom() <= area.bottom());
                }
                if height >= 3 {
                    assert_eq!(pieces[0].y, 0);
                    assert_eq!(pieces[0].height, 1);
                }
                if height >= 2 {
                    assert_eq!(pieces[3].bottom(), height);
                    assert_eq!(pieces[3].height, 1);
                }
            }
        }
    }
}
