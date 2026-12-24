//! How close the panel comes to the picture, and the search for closer settings.
//!
//! Both sides are compared relative to their own white, after the blur that turns
//! dots into colours at reading distance.

use crate::color::{linear_to_oklab, srgb_u8_to_linear, Oklab};
use crate::dither::reachable_target;
use crate::palette::Palette;
use crate::prep::{resize_linear, tone, PrepSettings};
use crate::{HEIGHT, WIDTH};
use image::imageops::FilterType;
use image::RgbImage;

/// Blur of the eye, in panel pixels.
const EYE_SIGMA: f32 = 1.5;
/// Size of the surroundings that local detail is judged against, in panel pixels.
const DETAIL_SIGMA: f32 = 12.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Score {
    /// Mean OKLab distance to the picture. 0 is identical, 0.02 is barely visible.
    pub colour: f32,
    /// Share of the local light-dark detail that survives, 0 to 1.
    pub detail: f32,
    /// Combined value minimised by the automatic fit. Lower is closer.
    pub cost: f32,
}

/// Compare a panel result, as reflectance relative to the paper, with the picture.
pub fn score(picture: &RgbImage, reflected: &[[f32; 3]]) -> Score {
    let scale = picture.width() as f32 / WIDTH as f32;
    Reference::new(picture, scale).score(reflected)
}

struct Reference {
    width: usize,
    scale: f32,
    colour: Vec<Oklab>,
    detail: Vec<f32>,
}

impl Reference {
    fn new(picture: &RgbImage, scale: f32) -> Self {
        let light: Vec<_> = picture.pixels().map(|p| srgb_u8_to_linear(p.0)).collect();
        let width = picture.width() as usize;
        let colour = seen(&light, width, scale);
        let detail = local_detail(&colour, width, scale);
        Self {
            width,
            scale,
            colour,
            detail,
        }
    }

    fn score(&self, reflected: &[[f32; 3]]) -> Score {
        let got = seen(reflected, self.width, self.scale);
        let got_detail = local_detail(&got, self.width, self.scale);
        let n = got.len() as f32;
        let (mut colour, mut light, mut hue, mut lost) = (0.0, 0.0, 0.0, 0.0);
        let (mut shared, mut power) = (0.0, 0.0);
        for i in 0..got.len() {
            let (a, b) = (self.colour[i], got[i]);
            colour += a.dist2(b).sqrt();
            light += (a.l - b.l).abs();
            hue += ((a.a - b.a).powi(2) + (a.b - b.b).powi(2)).sqrt();
            lost += (self.detail[i] - got_detail[i]).abs();
            shared += self.detail[i] * got_detail[i];
            power += self.detail[i] * self.detail[i];
        }
        Score {
            colour: colour / n,
            detail: if power / n < 1e-7 {
                1.0
            } else {
                (shared / power).clamp(0.0, 1.0)
            },
            cost: (LIGHT_WEIGHT * light + hue + DETAIL_WEIGHT * lost) / n,
        }
    }
}

/// The eye forgives an overall lighter picture more easily than lost detail.
const LIGHT_WEIGHT: f32 = 0.35;
const DETAIL_WEIGHT: f32 = 2.0;

/// Find the shadow, gamma, contrast and saturation settings that bring the panel
/// closest to a fitted picture. Fit, sharpening and dither method are kept.
pub fn auto_fit(fitted: &RgbImage, palette: &Palette, prep: &PrepSettings) -> (PrepSettings, f32) {
    // Dithering reproduces the reachable target, so the target alone is compared,
    // on a small copy.
    let small = resize_linear(fitted, WIDTH / 4, HEIGHT / 4, FilterType::Triangle);
    let reference = Reference::new(&small, 0.25);
    let cost = |v: &[f32; 4]| {
        let toned = tone(
            &small,
            &PrepSettings {
                gamma: v[1],
                contrast: v[2],
                saturation: v[3],
                brightness: 0.0,
                sharpen: 0.0,
                ..prep.clone()
            },
        );
        reference
            .score(&reachable_target(&toned, palette, v[0]))
            .cost
    };

    const LOW: [f32; 4] = [0.0, 0.6, 0.8, 0.8];
    const HIGH: [f32; 4] = [1.0, 1.8, 1.5, 1.6];
    let mut best = [0.5, 1.0, 1.0, 1.0];
    let mut best_cost = cost(&best);
    let mut step = [0.25, 0.2, 0.15, 0.2];
    while step[0] > 0.03 {
        let mut moved = false;
        for axis in 0..4 {
            for sign in [-1.0, 1.0] {
                let mut next = best;
                next[axis] = (next[axis] + sign * step[axis]).clamp(LOW[axis], HIGH[axis]);
                let next_cost = cost(&next);
                if next_cost < best_cost - 1e-5 {
                    best = next;
                    best_cost = next_cost;
                    moved = true;
                }
            }
        }
        if !moved {
            step = step.map(|s| s / 2.0);
        }
    }
    let prep = PrepSettings {
        gamma: best[1],
        contrast: best[2],
        saturation: best[3],
        brightness: 0.0,
        ..prep.clone()
    };
    (prep, best[0])
}

fn seen(light: &[[f32; 3]], width: usize, scale: f32) -> Vec<Oklab> {
    blur(light, width, EYE_SIGMA * scale)
        .into_iter()
        .map(linear_to_oklab)
        .collect()
}

fn local_detail(colour: &[Oklab], width: usize, scale: f32) -> Vec<f32> {
    let l: Vec<[f32; 1]> = colour.iter().map(|c| [c.l]).collect();
    blur(&l, width, DETAIL_SIGMA * scale)
        .iter()
        .zip(&l)
        .map(|(around, here)| here[0] - around[0])
        .collect()
}

fn blur<const C: usize>(src: &[[f32; C]], width: usize, sigma: f32) -> Vec<[f32; C]> {
    let radius = (2.5 * sigma).ceil() as i32;
    let mut kernel: Vec<f32> = (-radius..=radius)
        .map(|d| (-(d * d) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|k| *k /= total);
    let height = src.len() / width;
    let pass = |src: &[[f32; C]], dx: i32, dy: i32| {
        let mut out = vec![[0.0; C]; src.len()];
        for y in 0..height {
            for x in 0..width {
                let sum = &mut out[y * width + x];
                for (k, weight) in kernel.iter().enumerate() {
                    let d = k as i32 - radius;
                    let xx = (x as i32 + d * dx).clamp(0, width as i32 - 1) as usize;
                    let yy = (y as i32 + d * dy).clamp(0, height as i32 - 1) as usize;
                    let p = src[yy * width + xx];
                    for c in 0..C {
                        sum[c] += p[c] * weight;
                    }
                }
            }
        }
        out
    };
    pass(&pass(src, 1, 0), 0, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn gradient() -> RgbImage {
        RgbImage::from_fn(WIDTH, HEIGHT, |x, y| {
            let v = (x * 90 / WIDTH) as u8;
            let spot = if (x / 20 + y / 20) % 2 == 0 { 25 } else { 0 };
            Rgb([v + spot, v / 2 + spot, v + spot])
        })
    }

    #[test]
    fn identical_pictures_score_zero() {
        let img = gradient();
        let light: Vec<_> = img.pixels().map(|p| srgb_u8_to_linear(p.0)).collect();
        let s = score(&img, &light);
        assert!(s.colour < 1e-4 && s.detail > 0.999, "{s:?}");
    }

    #[test]
    fn auto_fit_is_no_worse_than_the_defaults() {
        let img = gradient();
        let palette = Palette::default();
        let cost = |prep: &PrepSettings, shadows: f32| {
            score(
                &img,
                &reachable_target(&tone(&img, prep), &palette, shadows),
            )
            .cost
        };
        let start = PrepSettings {
            sharpen: 0.0,
            ..PrepSettings::default()
        };
        let (prep, shadows) = auto_fit(&img, &palette, &start);
        let (before, after) = (cost(&start, 0.5), cost(&prep, shadows));
        assert!(after <= before + 0.002, "{after} instead of {before}");
    }
}
