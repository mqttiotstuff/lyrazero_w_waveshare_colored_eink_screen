use crate::color::{srgb_u8_to_oklab, Oklab};
use crate::palette::Palette;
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
    pub tone_map: bool,
    pub chroma: f32,
}

impl Default for DitherSettings {
    fn default() -> Self {
        Self {
            method: DitherMethod::Stucki,
            serpentine: true,
            error_strength: 1.0,
            tone_map: true,
            chroma: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DitherResult {
    pub indices: Vec<u8>,
    pub preview: RgbImage,
    pub device: RgbImage,
}

pub fn dither(src: &RgbImage, palette: &Palette, settings: &DitherSettings) -> DitherResult {
    assert_eq!(src.width(), WIDTH);
    assert_eq!(src.height(), HEIGHT);

    let mut lab = vec![Oklab::default(); PIXEL_COUNT];
    for (i, pixel) in src.pixels().enumerate() {
        lab[i] = srgb_u8_to_oklab([pixel[0], pixel[1], pixel[2]]);
    }
    if settings.tone_map {
        tone_map(&mut lab, palette, settings.chroma);
    } else if (settings.chroma - 1.0).abs() > f32::EPSILON {
        for c in &mut lab {
            c.a *= settings.chroma;
            c.b *= settings.chroma;
        }
    }

    let indices = match settings.method {
        DitherMethod::Nearest => nearest_map(&lab, palette),
        DitherMethod::Bayer => bayer_map(&lab, palette),
        method => error_diffuse(
            &lab,
            palette,
            method,
            settings.serpentine,
            settings.error_strength,
        ),
    };

    let mut preview = RgbImage::new(WIDTH, HEIGHT);
    let mut device = RgbImage::new(WIDTH, HEIGHT);
    for (i, index) in indices.iter().enumerate() {
        let x = (i as u32) % WIDTH;
        let y = (i as u32) / WIDTH;
        let ink = crate::palette::ink_from_index(*index as usize);
        preview.put_pixel(x, y, image::Rgb(palette.preview[*index as usize]));
        device.put_pixel(x, y, image::Rgb(ink.device_rgb()));
    }

    DitherResult {
        indices,
        preview,
        device,
    }
}

fn tone_map(lab: &mut [Oklab], palette: &Palette, chroma: f32) {
    let black = palette.oklab[0];
    let white = palette.oklab[1];
    let l_black = black.l;
    let l_white = white.l.max(l_black + 0.05);
    let max_chroma = palette.max_chroma().max(0.02);

    let mut l_min = f32::MAX;
    let mut l_max = f32::MIN;
    for c in lab.iter() {
        l_min = l_min.min(c.l);
        l_max = l_max.max(c.l);
    }
    let span = l_max - l_min;

    for c in lab.iter_mut() {
        let t = if span < 0.02 {
            c.l.clamp(0.0, 1.0)
        } else {
            ((c.l - l_min) / span).clamp(0.0, 1.0)
        };
        let src_chroma = c.chroma();
        if t <= 0.05 {
            *c = black;
            continue;
        }
        if t >= 0.95 && src_chroma < 0.03 {
            *c = white;
            continue;
        }

        c.l = l_black + t * (l_white - l_black);
        let axis_a = black.a + t * (white.a - black.a);
        let axis_b = black.b + t * (white.b - black.b);
        let mut a = c.a * chroma;
        let mut b = c.b * chroma;
        let chroma_now = (a * a + b * b).sqrt();
        if chroma_now > max_chroma {
            let scale = max_chroma / chroma_now;
            a *= scale;
            b *= scale;
        }
        c.a = axis_a + a;
        c.b = axis_b + b;
    }
}

fn clamp_lab(c: &mut Oklab, l_min: f32, l_max: f32, chroma_max: f32) {
    c.l = c.l.clamp(l_min, l_max);
    let chroma = c.chroma();
    if chroma > chroma_max {
        let scale = chroma_max / chroma;
        c.a *= scale;
        c.b *= scale;
    }
}

fn nearest_map(lab: &[Oklab], palette: &Palette) -> Vec<u8> {
    lab.iter()
        .map(|c| palette.nearest_photo(*c) as u8)
        .collect()
}

pub fn map_flat_art(src: &RgbImage, palette: &Palette) -> DitherResult {
    assert_eq!(src.width(), WIDTH);
    assert_eq!(src.height(), HEIGHT);
    let mut indices = vec![0u8; PIXEL_COUNT];
    let mut preview = RgbImage::new(WIDTH, HEIGHT);
    let mut device = RgbImage::new(WIDTH, HEIGHT);
    for (i, pixel) in src.pixels().enumerate() {
        let index = Palette::nearest_device([pixel[0], pixel[1], pixel[2]]);
        indices[i] = index as u8;
        let x = (i as u32) % WIDTH;
        let y = (i as u32) / WIDTH;
        let ink = crate::palette::ink_from_index(index);
        preview.put_pixel(x, y, image::Rgb(palette.preview[index]));
        device.put_pixel(x, y, image::Rgb(ink.device_rgb()));
    }
    DitherResult {
        indices,
        preview,
        device,
    }
}

fn bayer_map(lab: &[Oklab], palette: &Palette) -> Vec<u8> {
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
    let mut out = vec![0u8; PIXEL_COUNT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let i = (y * WIDTH + x) as usize;
            let t = (BAYER[(y % 8) as usize][(x % 8) as usize] as f32 + 0.5) / 64.0 - 0.5;
            let mut c = lab[i];
            c.l += t * 0.045;
            c.a += t * 0.02;
            c.b += t * 0.02;
            out[i] = palette.nearest_photo(c) as u8;
        }
    }
    out
}

fn error_diffuse(
    lab: &[Oklab],
    palette: &Palette,
    method: DitherMethod,
    serpentine: bool,
    strength: f32,
) -> Vec<u8> {
    let kernel = kernel(method);
    let mut work = lab.to_vec();
    let mut out = vec![0u8; PIXEL_COUNT];
    let w = WIDTH as i32;
    let h = HEIGHT as i32;
    let strength = strength.clamp(0.0, 1.0);
    let l_min = palette.l_black() - 0.04;
    let l_max = palette.l_white() + 0.04;
    let chroma_max = palette.max_chroma() * 1.35;

    for y in 0..h {
        let reverse = serpentine && y % 2 == 1;
        let xs: Box<dyn Iterator<Item = i32>> = if reverse {
            Box::new((0..w).rev())
        } else {
            Box::new(0..w)
        };
        for x in xs {
            let i = (y * w + x) as usize;
            clamp_lab(&mut work[i], l_min, l_max, chroma_max);
            let current = work[i];
            let chosen = palette.nearest_photo(current);
            out[i] = chosen as u8;
            let target = palette.oklab[chosen];
            let err = Oklab {
                l: (current.l - target.l) * strength,
                a: (current.a - target.a) * strength,
                b: (current.b - target.b) * strength,
            };
            for tap in kernel.taps {
                let dx = if reverse { -tap.dx } else { tap.dx };
                let xx = x + dx;
                let yy = y + tap.dy;
                if xx < 0 || xx >= w || yy < 0 || yy >= h {
                    continue;
                }
                let j = (yy * w + xx) as usize;
                let wgt = tap.weight / kernel.divisor;
                work[j].l += err.l * wgt;
                work[j].a += err.a * wgt;
                work[j].b += err.b * wgt;
                clamp_lab(&mut work[j], l_min, l_max, chroma_max);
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
    use crate::palette::{Ink, MEASURED_FEEDBACK};
    use image::{Rgb, RgbImage};

    fn solid(rgb: [u8; 3]) -> RgbImage {
        RgbImage::from_pixel(WIDTH, HEIGHT, Rgb(rgb))
    }

    #[test]
    fn solid_measured_white_stays_white() {
        let palette = Palette::default();
        let result = dither(
            &solid(MEASURED_FEEDBACK[Ink::White as usize]),
            &palette,
            &DitherSettings {
                tone_map: false,
                method: DitherMethod::Nearest,
                ..DitherSettings::default()
            },
        );
        assert!(result.indices.iter().all(|i| *i == Ink::White as u8));
    }

    #[test]
    fn tone_mapped_white_stays_white() {
        let palette = Palette::default();
        let result = dither(
            &solid([255, 255, 255]),
            &palette,
            &DitherSettings::default(),
        );
        let white = result
            .indices
            .iter()
            .filter(|i| **i == Ink::White as u8)
            .count();
        assert!(white * 100 / result.indices.len() > 98);
    }

    #[test]
    fn device_image_uses_canonical_palette() {
        let palette = Palette::default();
        let result = dither(&solid([20, 80, 200]), &palette, &DitherSettings::default());
        for pixel in result.device.pixels() {
            let rgb = [pixel[0], pixel[1], pixel[2]];
            assert!(Ink::ALL.iter().any(|ink| ink.device_rgb() == rgb));
        }
    }
}
