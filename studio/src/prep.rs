use crate::color::{clamp_u8, linear_to_srgb, linear_to_srgb_u8, srgb_to_linear};
use crate::{HEIGHT, WIDTH};
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb32FImage, RgbImage};
use std::io::Cursor;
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

#[derive(Clone, Debug, PartialEq)]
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
            contrast: 1.0,
            saturation: 1.0,
            gamma: 1.0,
            sharpen: 0.35,
        }
    }
}

pub fn load_rgb(path: &Path) -> Result<RgbImage, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    decode_rgb(path, &bytes)
}

/// Read a picture the right way up: phones store the rotation as a tag.
/// The name is only used to explain a failure.
pub fn decode_rgb(name: &Path, bytes: &[u8]) -> Result<RgbImage, String> {
    let fail = |e: &dyn std::fmt::Display| format!("cannot open {}: {e}", name.display());
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| fail(&e))?
        .into_decoder()
        .map_err(|e| fail(&e))?;
    let orientation = decoder.orientation().map_err(|e| fail(&e))?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| fail(&e))?;
    img.apply_orientation(orientation);
    Ok(img.to_rgb8())
}

/// Crop or letterbox to the panel size, without any tone change.
pub fn fit_source(src: &RgbImage, settings: &PrepSettings) -> RgbImage {
    let rotated;
    let img = if settings.rotate_portrait && src.height() > src.width() {
        rotated = image::imageops::rotate90(src);
        &rotated
    } else {
        src
    };
    let (w, h) = (img.width() as f32, img.height() as f32);
    let (sx, sy) = (WIDTH as f32 / w, HEIGHT as f32 / h);
    let scaled = |scale: f32| {
        (
            (w * scale).round().max(1.0) as u32,
            (h * scale).round().max(1.0) as u32,
        )
    };
    match settings.fit {
        FitMode::Stretch => resize_linear(img, WIDTH, HEIGHT, FilterType::Lanczos3),
        FitMode::Contain => {
            let (nw, nh) = scaled(sx.min(sy));
            let resized = resize_linear(img, nw.min(WIDTH), nh.min(HEIGHT), FilterType::Lanczos3);
            let mut canvas = RgbImage::from_pixel(WIDTH, HEIGHT, image::Rgb([255, 255, 255]));
            let x = (WIDTH - resized.width()) / 2;
            let y = (HEIGHT - resized.height()) / 2;
            image::imageops::overlay(&mut canvas, &resized, x.into(), y.into());
            canvas
        }
        FitMode::Cover => {
            let (nw, nh) = scaled(sx.max(sy));
            let (nw, nh) = (nw.max(WIDTH), nh.max(HEIGHT));
            let resized = resize_linear(img, nw, nh, FilterType::Lanczos3);
            let (x, y) = ((nw - WIDTH) / 2, (nh - HEIGHT) / 2);
            image::imageops::crop_imm(&resized, x, y, WIDTH, HEIGHT).to_image()
        }
    }
}

/// Apply the tone controls to a fitted picture.
pub fn tone(fitted: &RgbImage, settings: &PrepSettings) -> RgbImage {
    let mut rgb = fitted.clone();
    apply_tone(&mut rgb, settings);
    if settings.sharpen > 0.0 {
        unsharp(&mut rgb, settings.sharpen);
    }
    rgb
}

/// Resize by averaging light, not sRGB codes. A dotted picture shrunk on sRGB
/// codes looks darker than the panel seen from a distance.
pub fn resize_linear(img: &RgbImage, w: u32, h: u32, filter: FilterType) -> RgbImage {
    if img.dimensions() == (w, h) {
        return img.clone();
    }
    let decode: [f32; 256] = std::array::from_fn(|v| srgb_to_linear(v as f32 / 255.0));
    let light = Rgb32FImage::from_fn(img.width(), img.height(), |x, y| {
        image::Rgb(img.get_pixel(x, y).0.map(|v| decode[v as usize]))
    });
    let small = image::imageops::resize(&light, w, h, filter);
    RgbImage::from_fn(w, h, |x, y| {
        image::Rgb(linear_to_srgb_u8(small.get_pixel(x, y).0))
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_dots_keeps_the_average_light() {
        let dots = RgbImage::from_fn(200, 200, |x, y| {
            image::Rgb([if (x + y) % 2 == 0 { 255 } else { 0 }; 3])
        });
        let small = resize_linear(&dots, 50, 50, FilterType::Triangle);
        let v = small.get_pixel(25, 25)[0] as i32;
        // Half the light is sRGB 188, not 128.
        assert!((v - 188).abs() <= 3, "got {v}");
    }

    #[test]
    fn phone_rotation_tag_is_applied() {
        let path = Path::new("../screen_real_feedback/20261224_102932.jpg");
        if !path.exists() {
            return;
        }
        let img = load_rgb(path).expect("panel photo");
        assert!(img.height() > img.width(), "{:?}", img.dimensions());
    }
}
