//! The colours that seven inks can send back together.
//!
//! Dots side by side average their light, so in linear RGB every reachable colour
//! lies inside the convex hull of the seven reflectances. Colours outside it are
//! brought to the hull, giving up brightness first and hue last.

use crate::color::{linear_to_oklab, linear_to_srgb, oklab_to_linear_srgb, srgb_to_linear, Oklab};
use crate::palette::INK_COUNT;

/// Grid points per axis of the lookup table.
const N: usize = 33;
/// Steps along each hull edge when searching for the closest reachable colour.
const STEPS: usize = 24;

type Vec3 = [f32; 3];

#[derive(Debug)]
struct Facet {
    corners: [Vec3; 3],
    normal: Vec3,
}

#[derive(Debug)]
pub struct GamutMap {
    facets: Vec<Facet>,
    /// Reachable colour for each grid point. Input and output are both sRGB coded,
    /// so interpolation leaves already reachable colours unchanged.
    table: Vec<Vec3>,
}

impl GamutMap {
    pub fn new(inks: &[Vec3; INK_COUNT]) -> Self {
        let facets = hull(inks);
        let surface = surface(&facets, inks);
        let mut map = Self {
            facets,
            table: vec![[0.0; 3]; N * N * N],
        };
        let mut table = std::mem::take(&mut map.table);
        let fill = |start: usize, part: &mut [Vec3]| {
            for (k, out) in part.iter_mut().enumerate() {
                let i = start + k;
                let light = [i / (N * N), i / N % N, i % N]
                    .map(|v| srgb_to_linear(v as f32 / (N - 1) as f32));
                *out = map.closest(light, &surface).map(linear_to_srgb);
            }
        };
        // A browser has no threads, and reports no parallelism.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        if threads == 1 {
            fill(0, &mut table);
        } else {
            let chunk = table.len().div_ceil(threads);
            std::thread::scope(|scope| {
                for (t, part) in table.chunks_mut(chunk).enumerate() {
                    let fill = &fill;
                    scope.spawn(move || fill(t * chunk, part));
                }
            });
        }
        map.table = table;
        map
    }

    pub fn contains(&self, light: Vec3) -> bool {
        !self.facets.is_empty()
            && self
                .facets
                .iter()
                .all(|f| dot(f.normal, sub(light, f.corners[0])) <= 1e-4)
    }

    /// Closest reachable reflectance to a wanted colour.
    pub fn map(&self, want: Oklab) -> Vec3 {
        let at = oklab_to_linear_srgb(want).map(|v| linear_to_srgb(v) * (N - 1) as f32);
        let base = at.map(|v| (v as usize).min(N - 2));
        let mut out = [0.0; 3];
        for corner in 0..8 {
            let mut weight = 1.0;
            let mut index = 0;
            for axis in 0..3 {
                let up = corner >> axis & 1;
                let frac = at[axis] - base[axis] as f32;
                weight *= if up == 1 { frac } else { 1.0 - frac };
                index = index * N + base[axis] + up;
            }
            for c in 0..3 {
                out[c] += weight * self.table[index][c];
            }
        }
        out.map(srgb_to_linear)
    }

    fn closest(&self, light: Vec3, surface: &[(Vec3, Oklab)]) -> Vec3 {
        if self.contains(light) {
            return light;
        }
        let want = linear_to_oklab(light);
        surface
            .iter()
            .min_by(|a, b| difference(want, a.1).total_cmp(&difference(want, b.1)))
            .map_or(light, |best| best.0)
    }
}

/// Squared difference from `want`. For vivid colours a hue shift costs more, and a
/// loss of brightness less, than a loss of colourfulness. Greys have no hue, so the
/// adjustment fades in with chroma.
fn difference(want: Oklab, got: Oklab) -> f32 {
    let (dl, da, db) = (got.l - want.l, got.a - want.a, got.b - want.b);
    let chroma = want.chroma();
    if chroma < 1e-4 {
        return dl * dl + da * da + db * db;
    }
    let strength = (chroma / 0.06).min(1.0);
    let (ua, ub) = (want.a / chroma, want.b / chroma);
    let along = da * ua + db * ub;
    let across = db * ua - da * ub;
    (1.0 - 0.5 * strength) * dl * dl + along * along + (1.0 + 5.0 * strength) * across * across
}

fn hull(inks: &[Vec3; INK_COUNT]) -> Vec<Facet> {
    let mut facets = Vec::new();
    for a in 0..INK_COUNT {
        for b in a + 1..INK_COUNT {
            for c in b + 1..INK_COUNT {
                let corners = [inks[a], inks[b], inks[c]];
                let mut normal = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
                let length = dot(normal, normal).sqrt();
                if length < 1e-7 {
                    continue;
                }
                normal = normal.map(|v| v / length);
                let side = |i: usize| dot(normal, sub(inks[i], corners[0]));
                let (mut above, mut below) = (false, false);
                for i in 0..INK_COUNT {
                    above |= side(i) > 1e-6;
                    below |= side(i) < -1e-6;
                }
                match (above, below) {
                    (true, true) | (false, false) => continue,
                    (true, false) => normal = normal.map(|v| -v),
                    (false, true) => {}
                }
                facets.push(Facet { corners, normal });
            }
        }
    }
    facets
}

fn surface(facets: &[Facet], inks: &[Vec3; INK_COUNT]) -> Vec<(Vec3, Oklab)> {
    let mut points: Vec<Vec3> = inks.to_vec();
    for facet in facets {
        for i in 0..=STEPS {
            for j in 0..=STEPS - i {
                let w = [i, j, STEPS - i - j].map(|v| v as f32 / STEPS as f32);
                points.push(std::array::from_fn(|c| {
                    (0..3).map(|k| w[k] * facet.corners[k][c]).sum()
                }));
            }
        }
    }
    points
        .into_iter()
        .map(|p| (p, linear_to_oklab(p)))
        .collect()
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::srgb_u8_to_oklab;
    use crate::palette::Palette;

    #[test]
    fn reachable_colours_are_left_alone() {
        let palette = Palette::default();
        // Half white, a quarter red, a quarter green.
        let mix: Vec3 = std::array::from_fn(|c| {
            0.5 * palette.reflectance[1][c]
                + 0.25 * palette.reflectance[4][c]
                + 0.25 * palette.reflectance[2][c]
        });
        assert!(palette.gamut.contains(mix));
        let got = palette.gamut.map(linear_to_oklab(mix));
        for c in 0..3 {
            assert!((got[c] - mix[c]).abs() < 0.01, "{got:?} instead of {mix:?}");
        }
    }

    #[test]
    fn vivid_colours_keep_their_hue() {
        let palette = Palette::default();
        // Bright cyan is left out: green and blue inks only reach a dark teal.
        for rgb in [
            [0, 255, 0],
            [0, 0, 255],
            [255, 0, 0],
            [255, 255, 0],
            [255, 128, 0],
            [255, 0, 255],
        ] {
            let want = srgb_u8_to_oklab(rgb);
            let got = linear_to_oklab(palette.gamut.map(want));
            let turn = (got.b.atan2(got.a) - want.b.atan2(want.a)).to_degrees();
            let turn = (turn + 540.0).rem_euclid(360.0) - 180.0;
            assert!(turn.abs() < 20.0, "{rgb:?} turned by {turn:.0} degrees");
            assert!(got.chroma() > 0.03, "{rgb:?} became grey");
        }
    }
}
