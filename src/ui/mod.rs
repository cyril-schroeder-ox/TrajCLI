pub mod header;
pub mod help_overlay;

pub mod interface_panel;
pub mod layout;
pub mod statusbar;
pub mod viewport;

pub mod palette;

/// Move through a menu, including its first/last entries; empty lists stay at zero.
pub fn cycle_selection(current: usize, count: usize, direction: isize) -> usize {
    if count == 0 {
        return 0;
    }
    (current as isize + direction).rem_euclid(count as isize) as usize
}

/// A unique, bounded display name; UTF-8 boundaries are preserved.
pub fn copy_name(original: &str, exists: impl Fn(&str) -> bool) -> String {
    copy_name_limit(original, 256, exists)
}
pub fn copy_name_limit(original: &str, limit: usize, exists: impl Fn(&str) -> bool) -> String {
    for i in 1..=usize::MAX {
        let suffix = if i == 1 {
            " copy".into()
        } else {
            format!(" copy {i}")
        };
        let mut base = original.to_owned();
        while base.len() + suffix.len() > limit {
            base.pop();
        }
        let candidate = format!("{base}{suffix}");
        if !exists(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}
