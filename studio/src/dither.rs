use crate::color::{linear_to_oklab, srgb_u8_to_oklab};
use crate::palette::{LightView, Palette};
use crate::{HEIGHT, PIXEL_COUNT, WIDTH};
use image::RgbImage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DitherMethod {
    Stucki,
    Jarvis,
    FloydSteinberg,
    Sierra,
    Atkinson,
    Burkes,
    Bayer,
    Nearest,
}

impl DitherMethod {
    pub const ALL: [DitherMethod; 8] = [
        DitherMethod::Stucki,
        DitherMethod::Jarvis,
        DitherMethod::FloydSteinberg,
        DitherMethod::Sierra,
        DitherMethod::Atkinson,
        DitherMethod::Burkes,
        DitherMethod::Bayer,
        DitherMethod::Nearest,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DitherMethod::Stucki => "Stucki (best photo detail)",
            DitherMethod::Jarvis => "Jarvis-Judice-Ninke",
            DitherMethod::FloydSteinberg => "Floyd-Steinberg",
            DitherMethod::Sierra => "Sierra",
            DitherMethod::Atkinson => "Atkinson (higher contrast)",
            DitherMethod::Burkes => "Burkes",
            DitherMethod::Bayer => "Bayer 8x8",
            DitherMethod::Nearest => "Nearest ink, no dither",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DitherSettings {
    pub method: DitherMethod,
    pub serpentine: bool,
    pub error_strength: f32,
    /// 0: match lightness strictly, so tones darker than the black ink are lost.
    /// 1: lift the whole range so every shadow tone stays distinct, but paler.
    pub shadows: f32,
}

impl Default for DitherSettings {
    fn default() -> Self {
        Self {
            method: DitherMethod::Stucki,
            serpentine: true,
            error_strength: 1.0,
            shadows: 0.5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DitherResult {
    pub indices: Vec<u8>,
    pub device: RgbImage,
}

impl DitherResult {
    fn new(indices: Vec<u8>) -> Self {
        let device = paint(
            &indices,
            &crate::palette::Ink::ALL.map(|ink| ink.device_rgb()),
        );
        Self { indices, device }
    }

    /// The panel as drawn on the monitor under the chosen light.
    pub fn preview(&self, palette: &Palette, view: LightView) -> RgbImage {
        paint(&self.indices, &palette.screen_colours(view))
    }

    /// Light sent back by each pixel, relative to the paper.
    pub fn reflected(&self, palette: &Palette) -> Vec<[f32; 3]> {
        self.indices
            .iter()
            .map(|i| palette.reflectance[*i as usize])
            .collect()
    }
}

fn paint(indices: &[u8], colours: &[[u8; 3]]) -> RgbImage {
    RgbImage::from_fn(WIDTH, HEIGHT, |x, y| {
        image::Rgb(colours[indices[(y * WIDTH + x) as usize] as usize])
    })
}

/// Reflectance wanted at each pixel: the picture relative to its own white,
/// brought to the closest colour that a mix of the seven inks can send back.
pub fn reachable_target(src: &RgbImage, palette: &Palette, shadows: f32) -> Vec<[f32; 3]> {
    let black = palette.oklab[0];
    let shadows = shadows.clamp(0.0, 1.0);
    src.pixels()
        .map(|pixel| {
            let mut c = srgb_u8_to_oklab(pixel.0);
            // The black ink still reflects some light. Slide the dark end towards it.
            let lift = shadows * (1.0 - c.l).max(0.0);
            c.l += lift * black.l;
            c.a += lift * black.a;
            c.b += lift * black.b;
            palette.gamut.map(c)
        })
        .collect()
}

pub fn dither(target: &[[f32; 3]], palette: &Palette, settings: &DitherSettings) -> DitherResult {
    assert_eq!(target.len(), PIXEL_COUNT);
    DitherResult::new(match settings.method {
        DitherMethod::Nearest => target
            .iter()
            .map(|c| palette.nearest(linear_to_oklab(*c)) as u8)
            .collect(),
        DitherMethod::Bayer => ordered(target, palette),
        method => error_diffuse(
            target,
            palette,
            method,
            settings.serpentine,
            settings.error_strength,
        ),
    })
}

pub fn map_flat_art(src: &RgbImage) -> DitherResult {
    assert_eq!(src.width(), WIDTH);
    assert_eq!(src.height(), HEIGHT);
    DitherResult::new(
        src.pixels()
            .map(|pixel| Palette::nearest_device(pixel.0) as u8)
            .collect(),
    )
}

/// Ordered dither: build a short list of inks whose average light is the target,
/// sort it from dark to light, and let the pixel position pick one.
fn ordered(target: &[[f32; 3]], palette: &Palette) -> Vec<u8> {
    const BAYER: [[u8; 8]; 8] = [
        [0, 48, 12, 60, 3, 51, 15, 63],
        [32, 16, 44, 28, 35, 19, 47, 31],
        [8, 56, 4, 52, 11, 59, 7, 55],
        [40, 24, 36, 20, 43, 27, 39, 23],
        [2, 50, 14, 62, 1, 49, 13, 61],
        [34, 18, 46, 30, 33, 17, 45, 29],
        [10, 58, 6, 54, 9, 57, 5, 53],
        [42, 26, 38, 22, 41, 25, 37, 21],
    ];
    const MIX: usize = 32;
    let mut out = vec![0u8; PIXEL_COUNT];
    for (i, want) in target.iter().enumerate() {
        let mut left = *want;
        let mut inks = [0u8; MIX];
        for ink in &mut inks {
            let chosen = palette.nearest_reflectance(left);
            *ink = chosen as u8;
            for c in 0..3 {
                left[c] += want[c] - palette.reflectance[chosen][c];
            }
        }
        inks.sort_by(|a, b| {
            palette.oklab[*a as usize]
                .l
                .total_cmp(&palette.oklab[*b as usize].l)
        });
        let (x, y) = (i % WIDTH as usize, i / WIDTH as usize);
        out[i] = inks[BAYER[y % 8][x % 8] as usize * MIX / 64];
    }
    out
}

/// Error diffusion on quantities of light. The eye averages neighbouring dots in
/// linear light, so the remainder is spread there and nowhere else.
fn error_diffuse(
    target: &[[f32; 3]],
    palette: &Palette,
    method: DitherMethod,
    serpentine: bool,
    strength: f32,
) -> Vec<u8> {
    let kernel = kernel(method);
    let mut work = target.to_vec();
    let mut out = vec![0u8; PIXEL_COUNT];
    let w = WIDTH as i32;
    let h = HEIGHT as i32;
    let strength = strength.clamp(0.0, 1.0);

    for y in 0..h {
        let reverse = serpentine && y % 2 == 1;
        for step in 0..w {
            let x = if reverse { w - 1 - step } else { step };
            let i = (y * w + x) as usize;
            let current = work[i];
            let chosen = palette.nearest_reflectance(current);
            out[i] = chosen as u8;
            let ink = palette.reflectance[chosen];
            for tap in kernel.taps {
                let xx = x + if reverse { -tap.dx } else { tap.dx };
                let yy = y + tap.dy;
                if xx < 0 || xx >= w || yy >= h {
                    continue;
                }
                let share = strength * tap.weight / kernel.divisor;
                let next = &mut work[(yy * w + xx) as usize];
                for c in 0..3 {
                    next[c] += (current[c] - ink[c]) * share;
                }
            }
        }
    }
    out
}

struct Tap {
    dx: i32,
    dy: i32,
    weight: f32,
}

struct Kernel {
    taps: &'static [Tap],
    divisor: f32,
}

fn kernel(method: DitherMethod) -> Kernel {
    match method {
        DitherMethod::FloydSteinberg => Kernel {
            taps: &FS,
            divisor: 16.0,
        },
        DitherMethod::Stucki => Kernel {
            taps: &STUCKI,
            divisor: 42.0,
        },
        DitherMethod::Jarvis => Kernel {
            taps: &JARVIS,
            divisor: 48.0,
        },
        DitherMethod::Sierra => Kernel {
            taps: &SIERRA,
            divisor: 32.0,
        },
        DitherMethod::Atkinson => Kernel {
            taps: &ATKINSON,
            divisor: 8.0,
        },
        DitherMethod::Burkes => Kernel {
            taps: &BURKES,
            divisor: 32.0,
        },
        DitherMethod::Bayer | DitherMethod::Nearest => Kernel {
            taps: &[],
            divisor: 1.0,
        },
    }
}

const FS: [Tap; 4] = [
    Tap {
        dx: 1,
        dy: 0,
        weight: 7.0,
    },
    Tap {
        dx: -1,
        dy: 1,
        weight: 3.0,
    },
    Tap {
        dx: 0,
        dy: 1,
        weight: 5.0,
    },
    Tap {
        dx: 1,
        dy: 1,
        weight: 1.0,
    },
];

const STUCKI: [Tap; 12] = [
    Tap {
        dx: 1,
        dy: 0,
        weight: 8.0,
    },
    Tap {
        dx: 2,
        dy: 0,
        weight: 4.0,
    },
    Tap {
        dx: -2,
        dy: 1,
        weight: 2.0,
    },
    Tap {
        dx: -1,
        dy: 1,
        weight: 4.0,
    },
    Tap {
        dx: 0,
        dy: 1,
        weight: 8.0,
    },
    Tap {
        dx: 1,
        dy: 1,
        weight: 4.0,
    },
    Tap {
        dx: 2,
        dy: 1,
        weight: 2.0,
    },
    Tap {
        dx: -2,
        dy: 2,
        weight: 1.0,
    },
    Tap {
        dx: -1,
        dy: 2,
        weight: 2.0,
    },
    Tap {
        dx: 0,
        dy: 2,
        weight: 4.0,
    },
    Tap {
        dx: 1,
        dy: 2,
        weight: 2.0,
    },
    Tap {
        dx: 2,
        dy: 2,
        weight: 1.0,
    },
];

const JARVIS: [Tap; 12] = [
    Tap {
        dx: 1,
        dy: 0,
        weight: 7.0,
    },
    Tap {
        dx: 2,
        dy: 0,
        weight: 5.0,
    },
    Tap {
        dx: -2,
        dy: 1,
        weight: 3.0,
    },
    Tap {
        dx: -1,
        dy: 1,
        weight: 5.0,
    },
    Tap {
        dx: 0,
        dy: 1,
        weight: 7.0,
    },
    Tap {
        dx: 1,
        dy: 1,
        weight: 5.0,
    },
    Tap {
        dx: 2,
        dy: 1,
        weight: 3.0,
    },
    Tap {
        dx: -2,
        dy: 2,
        weight: 1.0,
    },
    Tap {
        dx: -1,
        dy: 2,
        weight: 3.0,
    },
    Tap {
        dx: 0,
        dy: 2,
        weight: 5.0,
    },
    Tap {
        dx: 1,
        dy: 2,
        weight: 3.0,
    },
    Tap {
        dx: 2,
        dy: 2,
        weight: 1.0,
    },
];

const SIERRA: [Tap; 10] = [
    Tap {
        dx: 1,
        dy: 0,
        weight: 5.0,
    },
    Tap {
        dx: 2,
        dy: 0,
        weight: 3.0,
    },
    Tap {
        dx: -2,
        dy: 1,
        weight: 2.0,
    },
    Tap {
        dx: -1,
        dy: 1,
        weight: 4.0,
    },
    Tap {
        dx: 0,
        dy: 1,
        weight: 5.0,
    },
    Tap {
        dx: 1,
        dy: 1,
        weight: 4.0,
    },
    Tap {
        dx: 2,
        dy: 1,
        weight: 2.0,
    },
    Tap {
        dx: -1,
        dy: 2,
        weight: 2.0,
    },
    Tap {
        dx: 0,
        dy: 2,
        weight: 3.0,
    },
    Tap {
        dx: 1,
        dy: 2,
        weight: 2.0,
    },
];

const ATKINSON: [Tap; 6] = [
    Tap {
        dx: 1,
        dy: 0,
        weight: 1.0,
    },
    Tap {
        dx: 2,
        dy: 0,
        weight: 1.0,
    },
    Tap {
        dx: -1,
        dy: 1,
        weight: 1.0,
    },
    Tap {
        dx: 0,
        dy: 1,
        weight: 1.0,
    },
    Tap {
        dx: 1,
        dy: 1,
        weight: 1.0,
    },
    Tap {
        dx: 0,
        dy: 2,
        weight: 1.0,
    },
];

const BURKES: [Tap; 7] = [
    Tap {
        dx: 1,
        dy: 0,
        weight: 8.0,
    },
    Tap {
        dx: 2,
        dy: 0,
        weight: 4.0,
    },
    Tap {
        dx: -2,
        dy: 1,
        weight: 2.0,
    },
    Tap {
        dx: -1,
        dy: 1,
        weight: 4.0,
    },
    Tap {
        dx: 0,
        dy: 1,
        weight: 8.0,
    },
    Tap {
        dx: 1,
        dy: 1,
        weight: 4.0,
    },
    Tap {
        dx: 2,
        dy: 1,
        weight: 2.0,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Ink;
    use image::Rgb;

    fn run(rgb: [u8; 3], method: DitherMethod) -> (Vec<[f32; 3]>, DitherResult) {
        let palette = Palette::default();
        let settings = DitherSettings {
            method,
            ..DitherSettings::default()
        };
        let src = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb(rgb));
        let target = reachable_target(&src, &palette, settings.shadows);
        let result = dither(&target, &palette, &settings);
        (target, result)
    }

    fn share(result: &DitherResult, ink: Ink) -> f32 {
        result.indices.iter().filter(|i| **i == ink as u8).count() as f32 / PIXEL_COUNT as f32
    }

    #[test]
    fn white_and_black_stay_pure() {
        for method in DitherMethod::ALL {
            let (_, white) = run([255, 255, 255], method);
            assert!(share(&white, Ink::White) > 0.98, "white with {method:?}");
            let (_, black) = run([0, 0, 0], method);
            assert!(share(&black, Ink::Black) > 0.98, "black with {method:?}");
        }
    }

    /// The point of dithering a reflective panel: seen from afar, the dots must
    /// send back the same light as the target.
    #[test]
    fn dots_average_to_the_target_light() {
        let palette = Palette::default();
        for method in [
            DitherMethod::Stucki,
            DitherMethod::FloydSteinberg,
            DitherMethod::Jarvis,
            DitherMethod::Bayer,
        ] {
            for rgb in [
                [128, 128, 128],
                [90, 110, 140],
                [200, 120, 80],
                [0, 180, 40],
            ] {
                let (target, result) = run(rgb, method);
                let light = result.reflected(&palette);
                for c in 0..3 {
                    let mean = light.iter().map(|p| p[c] as f64).sum::<f64>() / PIXEL_COUNT as f64;
                    let want = target[0][c] as f64;
                    assert!(
                        (mean - want).abs() < 0.025,
                        "{method:?} {rgb:?} channel {c}: {mean:.3} instead of {want:.3}"
                    );
                }
            }
        }
    }

    #[test]
    fn device_image_uses_canonical_palette() {
        let (_, result) = run([20, 80, 200], DitherMethod::Stucki);
        for pixel in result.device.pixels() {
            assert!(Ink::ALL.iter().any(|ink| ink.device_rgb() == pixel.0));
        }
    }
}
