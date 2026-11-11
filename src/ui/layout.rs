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

#[cfg(test)]
mod tests {
    use super::*;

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
