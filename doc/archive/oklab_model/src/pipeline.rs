use crate::dither::{dither, DitherResult, DitherSettings};
use crate::export::{write_png, write_ppm};
use crate::palette::{Ink, Palette};
use crate::prep::{load_rgb, prepare, PrepSettings};
use crate::{HEIGHT, WIDTH};
use image::RgbImage;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workflow {
    Designed,
    Photograph,
}

impl Workflow {
    pub fn label(self) -> &'static str {
        match self {
            Workflow::Designed => "Designed image",
            Workflow::Photograph => "Photograph",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Workflow::Designed => {
                "Keep the seven inks solid and preview the colours of the real panel."
            }
            Workflow::Photograph => {
                "Fit, tone and dither a picture so the panel can show it."
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct StudioSettings {
    pub workflow: Workflow,
    pub prep: PrepSettings,
    pub dither: DitherSettings,
}

impl Default for StudioSettings {
    fn default() -> Self {
        Self {
            workflow: Workflow::Photograph,
            prep: PrepSettings::default(),
            dither: DitherSettings::default(),
        }
    }
}

pub struct Prepared {
    pub source_fitted: RgbImage,
    pub result: DitherResult,
    pub workflow: Workflow,
}

pub fn detect_workflow(src: &RgbImage, prep: &PrepSettings) -> Workflow {
    let fitted = prepare(src, &identity_prep(prep));
    if looks_like_flat_art(&fitted) {
        Workflow::Designed
    } else {
        Workflow::Photograph
    }
}

pub fn process_image(src: &RgbImage, palette: &Palette, settings: &StudioSettings) -> Prepared {
    match settings.workflow {
        Workflow::Designed => {
            let source_fitted = prepare(src, &identity_prep(&settings.prep));
            let result = crate::dither::map_flat_art(&source_fitted, palette);
            Prepared {
                source_fitted,
                result,
                workflow: Workflow::Designed,
            }
        }
        Workflow::Photograph => {
            let source_fitted = prepare(src, &settings.prep);
            let result = dither(&source_fitted, palette, &settings.dither);
            Prepared {
                source_fitted,
                result,
                workflow: Workflow::Photograph,
            }
        }
    }
}

fn identity_prep(prep: &PrepSettings) -> PrepSettings {
    PrepSettings {
        fit: prep.fit,
        rotate_portrait: prep.rotate_portrait,
        brightness: 0.0,
        contrast: 1.0,
        saturation: 1.0,
        gamma: 1.0,
        sharpen: 0.0,
    }
}

fn looks_like_flat_art(img: &RgbImage) -> bool {
    if img.width() != WIDTH || img.height() != HEIGHT {
        return false;
    }
    let mut matched = 0usize;
    let total = (WIDTH * HEIGHT) as usize;
    for pixel in img.pixels() {
        let rgb = [pixel[0], pixel[1], pixel[2]];
        if Ink::ALL.iter().any(|ink| near(rgb, ink.device_rgb(), 18)) {
            matched += 1;
        }
    }
    matched * 100 / total >= 98
}

fn near(a: [u8; 3], b: [u8; 3], tol: i32) -> bool {
    (a[0] as i32 - b[0] as i32).abs() <= tol
        && (a[1] as i32 - b[1] as i32).abs() <= tol
        && (a[2] as i32 - b[2] as i32).abs() <= tol
}

pub fn process_path(
    path: &Path,
    palette: &Palette,
    settings: &StudioSettings,
) -> Result<Prepared, String> {
    let src = load_rgb(path)?;
    Ok(process_image(&src, palette, settings))
}

pub fn export_ppm_and_preview(
    prepared: &Prepared,
    ppm_path: &Path,
    preview_path: Option<&Path>,
) -> Result<(), String> {
    write_ppm(ppm_path, &prepared.result.device)?;
    if let Some(path) = preview_path {
        write_png(path, &prepared.result.preview)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dither::{dither, DitherSettings};
    use crate::palette::Ink;
    use image::{Rgb, RgbImage};

    #[test]
    fn flat_red_art_keeps_red_ink() {
        let mut img = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb([255, 255, 255]));
        for y in 40..200 {
            for x in 40..200 {
                img.put_pixel(x, y, Rgb([255, 0, 0]));
            }
        }
        let settings = StudioSettings {
            workflow: Workflow::Designed,
            ..StudioSettings::default()
        };
        let prepared = process_image(&img, &Palette::default(), &settings);
        assert_eq!(prepared.workflow, Workflow::Designed);
        assert_eq!(
            prepared.result.indices[(80 * WIDTH + 80) as usize],
            Ink::Red as u8
        );
        assert_eq!(
            prepared.result.device.get_pixel(80, 80).0,
            Ink::Red.device_rgb()
        );
    }

    #[test]
    fn photo_black_and_green_keep_their_inks() {
        let palette = Palette::default();
        let black = dither(
            &RgbImage::from_pixel(WIDTH, HEIGHT, Rgb([0, 0, 0])),
            &palette,
            &DitherSettings::default(),
        );
        let black_n = black
            .indices
            .iter()
            .filter(|i| **i == Ink::Black as u8)
            .count();
        assert!(black_n * 100 / black.indices.len() > 98);

        let green = dither(
            &RgbImage::from_pixel(WIDTH, HEIGHT, Rgb([0, 180, 40])),
            &palette,
            &DitherSettings::default(),
        );
        let green_n = green
            .indices
            .iter()
            .filter(|i| **i == Ink::Green as u8)
            .count();
        assert!(
            green_n * 100 / green.indices.len() > 15,
            "green ink count {green_n}"
        );

        let mut photo = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb([240, 240, 245]));
        for y in 180..300 {
            for x in 320..480 {
                photo.put_pixel(x, y, Rgb([25, 25, 30]));
            }
        }
        for y in 40..140 {
            for x in 40..180 {
                photo.put_pixel(x, y, Rgb([0, 170, 50]));
            }
        }
        let prepared = process_image(&photo, &palette, &StudioSettings::default());
        assert_eq!(prepared.workflow, Workflow::Photograph);
        let eye_black = (200..280)
            .flat_map(|y| (350..450).map(move |x| (x, y)))
            .filter(|(x, y)| prepared.result.indices[(y * WIDTH + x) as usize] == Ink::Black as u8)
            .count();
        assert!(eye_black > 2000, "dark block black pixels {eye_black}");
    }

    #[test]
    fn detect_designed_art_and_photograph() {
        let mut art = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb([255, 255, 255]));
        for y in 40..200 {
            for x in 40..200 {
                art.put_pixel(x, y, Rgb([255, 0, 0]));
            }
        }
        assert_eq!(
            detect_workflow(&art, &PrepSettings::default()),
            Workflow::Designed
        );

        let photo = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb([90, 110, 140]));
        assert_eq!(
            detect_workflow(&photo, &PrepSettings::default()),
            Workflow::Photograph
        );
    }

    #[test]
    fn demo_png_is_detected_as_designed() {
        let path = std::path::Path::new("../screen_sw/assets/demo.png");
        if !path.exists() {
            return;
        }
        let img = crate::prep::load_rgb(path).expect("demo.png");
        assert_eq!(
            detect_workflow(&img, &PrepSettings::default()),
            Workflow::Designed
        );
        let settings = StudioSettings {
            workflow: Workflow::Designed,
            ..StudioSettings::default()
        };
        let prepared = process_image(&img, &Palette::default(), &settings);
        let palette = Palette::default();
        let mut seen = [false; 7];
        for pixel in prepared.result.preview.pixels() {
            let rgb = [pixel[0], pixel[1], pixel[2]];
            let idx = palette
                .preview
                .iter()
                .position(|c| *c == rgb)
                .expect("preview pixel must be a measured ink");
            seen[idx] = true;
        }
        assert!(seen.iter().all(|v| *v), "demo preview should use all seven inks");
    }
}
