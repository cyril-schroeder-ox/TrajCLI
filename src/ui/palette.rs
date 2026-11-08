//! Text rendering defaults to ANSI-256, including Apple Terminal over SSH.
use ratatui::style::Color;

pub fn ansi256(color: Color) -> Color {
    let Color::Rgb(r, g, b) = color else {
        return color;
    };
    let levels = [0u8, 95, 135, 175, 215, 255];
    let nearest = |value: u8| -> usize {
        match value {
            0..=47 => 0,
            48..=115 => 1,
            116..=155 => 2,
            156..=195 => 3,
            196..=235 => 4,
            _ => 5,
        }
    };
    let (ri, gi, bi) = (nearest(r), nearest(g), nearest(b));
    let squared = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
    let cube_error = squared(r, levels[ri]) + squared(g, levels[gi]) + squared(b, levels[bi]);
    let mean = (r as i32 + g as i32 + b as i32) / 3;
    let gray = ((mean - 8 + 5) / 10).clamp(0, 23) as u8;
    let gray_value = 8 + 10 * gray;
    let gray_error = squared(r, gray_value) + squared(g, gray_value) + squared(b, gray_value);
    Color::Indexed(if gray_error < cube_error {
        232 + gray
    } else {
        (16 + 36 * ri + 6 * gi + bi) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn channel_thresholds_match_original_nearest_search() {
        let levels = [0u8, 95, 135, 175, 215, 255];
        for value in 0..=255u8 {
            let nearest = levels
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| (**v as i32 - value as i32).abs())
                .unwrap()
                .0;
            let cube = levels[nearest];
            // Keep other channels on a cube corner, avoiding the grayscale branch.
            let expected = 16 + 36 * nearest + 5;
            assert_eq!(
                ansi256(Color::Rgb(value, 0, 255)),
                Color::Indexed(expected as u8),
                "{value}, nearest={cube}"
            );
        }
    }
    #[test]
    fn palette_keeps_primaries_and_grayscale() {
        assert_eq!(ansi256(Color::Rgb(255, 0, 0)), Color::Indexed(196));
        assert_eq!(ansi256(Color::Rgb(0, 255, 0)), Color::Indexed(46));
        assert_eq!(ansi256(Color::Rgb(128, 128, 128)), Color::Indexed(244));
        assert_eq!(ansi256(Color::Reset), Color::Reset);
    }
}
