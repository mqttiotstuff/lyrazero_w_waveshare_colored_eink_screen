use crate::color::{clamp_u8, linear_to_srgb, srgb_to_linear};
use crate::{HEIGHT, WIDTH};
use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitMode {
    Cover,
    Contain,
    Stretch,
}

impl FitMode {
    pub fn label(self) -> &'static str {
        match self {
            FitMode::Cover => "Cover (crop)",
            FitMode::Contain => "Contain (letterbox)",
            FitMode::Stretch => "Stretch",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PrepSettings {
    pub fit: FitMode,
    pub rotate_portrait: bool,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub gamma: f32,
    pub sharpen: f32,
}

impl Default for PrepSettings {
    fn default() -> Self {
        Self {
            fit: FitMode::Cover,
            rotate_portrait: true,
            brightness: 0.0,
            contrast: 1.12,
            saturation: 1.08,
            gamma: 1.0,
            sharpen: 0.35,
        }
    }
}

pub fn load_rgb(path: &Path) -> Result<RgbImage, String> {
    let img = image::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    Ok(img.to_rgb8())
}

pub fn prepare(src: &RgbImage, settings: &PrepSettings) -> RgbImage {
    let mut img = DynamicImage::ImageRgb8(src.clone());
    if settings.rotate_portrait && img.height() > img.width() {
        img = img.rotate90();
    }
    let fitted = fit_to_panel(&img, settings.fit);
    let mut rgb = fitted.to_rgb8();
    apply_tone(&mut rgb, settings);
    if settings.sharpen > 0.0 {
        unsharp(&mut rgb, settings.sharpen);
    }
    rgb
}

fn fit_to_panel(img: &DynamicImage, fit: FitMode) -> DynamicImage {
    match fit {
        FitMode::Stretch => img.resize_exact(WIDTH, HEIGHT, FilterType::Lanczos3),
        FitMode::Contain => {
            let resized = img.resize(WIDTH, HEIGHT, FilterType::Lanczos3);
            let mut canvas = RgbImage::from_pixel(WIDTH, HEIGHT, image::Rgb([255, 255, 255]));
            let x = (WIDTH - resized.width()) / 2;
            let y = (HEIGHT - resized.height()) / 2;
            image::imageops::overlay(&mut canvas, &resized.to_rgb8(), x.into(), y.into());
            DynamicImage::ImageRgb8(canvas)
        }
        FitMode::Cover => {
            let scale =
                (WIDTH as f32 / img.width() as f32).max(HEIGHT as f32 / img.height() as f32);
            let nw = (img.width() as f32 * scale).round().max(WIDTH as f32) as u32;
            let nh = (img.height() as f32 * scale).round().max(HEIGHT as f32) as u32;
            let resized = img.resize_exact(nw, nh, FilterType::Lanczos3);
            let x = (nw - WIDTH) / 2;
            let y = (nh - HEIGHT) / 2;
            resized.crop_imm(x, y, WIDTH, HEIGHT)
        }
    }
}

fn apply_tone(img: &mut RgbImage, settings: &PrepSettings) {
    let brightness = settings.brightness;
    let contrast = settings.contrast;
    let saturation = settings.saturation;
    let gamma = settings.gamma.max(0.05);
    for pixel in img.pixels_mut() {
        let mut r = pixel[0] as f32 / 255.0;
        let mut g = pixel[1] as f32 / 255.0;
        let mut b = pixel[2] as f32 / 255.0;

        r = (r - 0.5) * contrast + 0.5 + brightness;
        g = (g - 0.5) * contrast + 0.5 + brightness;
        b = (b - 0.5) * contrast + 0.5 + brightness;

        let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        r = gray + (r - gray) * saturation;
        g = gray + (g - gray) * saturation;
        b = gray + (b - gray) * saturation;

        r = linear_to_srgb(srgb_to_linear(r.clamp(0.0, 1.0)).powf(1.0 / gamma));
        g = linear_to_srgb(srgb_to_linear(g.clamp(0.0, 1.0)).powf(1.0 / gamma));
        b = linear_to_srgb(srgb_to_linear(b.clamp(0.0, 1.0)).powf(1.0 / gamma));

        pixel[0] = clamp_u8(r * 255.0);
        pixel[1] = clamp_u8(g * 255.0);
        pixel[2] = clamp_u8(b * 255.0);
    }
}

fn unsharp(img: &mut RgbImage, amount: f32) {
    let src = img.clone();
    let w = img.width() as i32;
    let h = img.height() as i32;
    let amount = amount.clamp(0.0, 2.0);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 3];
            let mut n = 0.0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let xx = (x + dx).clamp(0, w - 1) as u32;
                    let yy = (y + dy).clamp(0, h - 1) as u32;
                    let p = src.get_pixel(xx, yy);
                    acc[0] += p[0] as f32;
                    acc[1] += p[1] as f32;
                    acc[2] += p[2] as f32;
                    n += 1.0;
                }
            }
            let p = src.get_pixel(x as u32, y as u32);
            let out = img.get_pixel_mut(x as u32, y as u32);
            for c in 0..3 {
                let blur = acc[c] / n;
                let sharp = p[c] as f32 + amount * (p[c] as f32 - blur);
                out[c] = clamp_u8(sharp);
            }
        }
    }
}
