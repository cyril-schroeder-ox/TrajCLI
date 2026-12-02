/// Shared molecular-canvas background for terminals, pixel protocols and exports.
pub const DEFAULT_BACKGROUND: [u8; 3] = [18, 18, 18];

pub mod bond;
pub mod camera;
pub mod color;
pub mod framebuffer;
pub mod hd;
pub mod kitty_png;
pub mod mesh;
pub mod octant;
pub mod quality;
pub mod ribbon;
pub mod snapshot;
pub mod sphere;
pub mod surface;

pub mod fine_dots;

pub mod silhouette;

pub mod glow;

pub mod properties;

pub mod nucleotides;

pub mod axes;
pub mod molecules;

pub mod scalar;
