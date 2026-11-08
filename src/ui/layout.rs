//! Reserve visible rows for controls before assigning the remaining viewport.
use ratatui::layout::{Constraint, Direction, Layout, Rect};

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
