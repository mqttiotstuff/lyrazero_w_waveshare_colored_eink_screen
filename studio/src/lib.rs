//! Dithering core for the Waveshare 7.3inch e-Paper (F).
//!
//! Two workflows share this core:
//! - Designed image: keep the seven inks solid and preview the photographed panel colours.
//! - Photograph: fit, tone and dither another picture, then write a PPM for the panel.
//!
//! The panel reflects light and the monitor emits it. Inks are therefore stored as
//! reflectances relative to the paper, mixed in linear light, and given a light
//! only when they are drawn on the monitor.
//! The exported PPM uses the canonical driver colours so `screen_sw` can pack
//! each pixel without a second guess.

pub mod color;
pub mod dither;
pub mod export;
pub mod gamut;
pub mod palette;
pub mod pipeline;
pub mod prep;
pub mod score;

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 480;
pub const PIXEL_COUNT: usize = (WIDTH * HEIGHT) as usize;
