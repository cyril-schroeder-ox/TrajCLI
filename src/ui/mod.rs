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
