use crate::dither::{dither, reachable_target, DitherResult, DitherSettings};
use crate::export::{write_png, write_ppm};
use crate::palette::{Ink, LightView, Palette};
use crate::prep::{fit_source, tone, PrepSettings};
use crate::score::{score, Score};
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
            Workflow::Designed => "Keep the seven inks solid and preview how the panel will look.",
            Workflow::Photograph => {
                "Find the dots whose reflected light comes closest to a picture."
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
    /// Picture cropped to the panel, before any tone change.
    pub source_fitted: RgbImage,
    /// Closest continuous colours the inks can reach, relative to the paper.
    /// Only for photographs.
    pub target: Option<Vec<[f32; 3]>>,
    pub result: DitherResult,
    pub score: Score,
    pub workflow: Workflow,
}

pub fn detect_workflow(src: &RgbImage, prep: &PrepSettings) -> Workflow {
    if looks_like_flat_art(&fit_source(src, prep)) {
        Workflow::Designed
    } else {
        Workflow::Photograph
    }
}

pub fn process_image(src: &RgbImage, palette: &Palette, settings: &StudioSettings) -> Prepared {
    process_fitted(fit_source(src, &settings.prep), palette, settings)
}

pub fn process_fitted(
    source_fitted: RgbImage,
    palette: &Palette,
    settings: &StudioSettings,
) -> Prepared {
    let (target, result) = match settings.workflow {
        Workflow::Designed => (None, crate::dither::map_flat_art(&source_fitted)),
        Workflow::Photograph => {
            let toned = tone(&source_fitted, &settings.prep);
            let target = reachable_target(&toned, palette, settings.dither.shadows);
            let result = dither(&target, palette, &settings.dither);
            (Some(target), result)
        }
    };
    let score = score(&source_fitted, &result.reflected(palette));
    Prepared {
        source_fitted,
        target,
        result,
        score,
        workflow: settings.workflow,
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

pub fn export_ppm_and_preview(
    prepared: &Prepared,
    palette: &Palette,
    view: LightView,
    ppm_path: &Path,
    preview_path: Option<&Path>,
) -> Result<(), String> {
    write_ppm(ppm_path, &prepared.result.device)?;
    if let Some(path) = preview_path {
        write_png(path, &prepared.result.preview(palette, view))?;
    }
    Ok(())
}

/// Chart for measuring the inks from a photo. Every patch sits between strips of
/// bare paper, so its colour can be compared with the light falling right there.
/// Each ink appears twice, far apart, to reveal uneven light and glare.
pub fn calibration_chart() -> RgbImage {
    const COLUMNS: u32 = 7;
    const PATCH: u32 = 72;
    let (cell_w, cell_h) = (WIDTH / COLUMNS, HEIGHT / 2);
    RgbImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let (column, row) = ((x / cell_w).min(COLUMNS - 1), y / cell_h);
        let (dx, dy) = (x - column * cell_w, y - row * cell_h);
        let (left, top) = ((cell_w - PATCH) / 2, (cell_h - 2 * PATCH) / 2);
        let inside = (left..left + PATCH).contains(&dx) && (top..top + 2 * PATCH).contains(&dy);
        // The white patch would vanish on paper, so frame both white patches.
        let ink = Ink::ALL[((column + row * 3) % COLUMNS) as usize];
        let edge =
            dx < left + 2 || dx >= left + PATCH - 2 || dy < top + 2 || dy >= top + 2 * PATCH - 2;
        image::Rgb(match (inside, ink) {
            (true, Ink::White) if edge => Ink::Black.device_rgb(),
            (true, ink) => ink.device_rgb(),
            (false, _) => Ink::White.device_rgb(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn photo_keeps_dark_and_green_areas() {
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
        let prepared = process_image(&photo, &Palette::default(), &StudioSettings::default());
        assert_eq!(prepared.workflow, Workflow::Photograph);
        let count = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>, ink: Ink| {
            ys.flat_map(|y| xs.clone().map(move |x| (y * WIDTH + x) as usize))
                .filter(|i| prepared.result.indices[*i] == ink as u8)
                .count()
        };
        let black = count(350..450, 200..280, Ink::Black);
        assert!(
            black > 5000,
            "black dots in the dark block: {black} of 8000"
        );
        let green = count(60..160, 60..120, Ink::Green);
        assert!(
            green > 3000,
            "green dots in the green block: {green} of 6000"
        );
    }

    #[test]
    fn calibration_chart_is_solid_artwork_with_every_ink() {
        let chart = calibration_chart();
        assert!(looks_like_flat_art(&chart));
        for ink in Ink::ALL {
            let n = chart.pixels().filter(|p| p.0 == ink.device_rgb()).count();
            assert!(n >= 2 * 60 * 120, "{ink:?}: {n}");
        }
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
        for pixel in prepared.result.preview(&palette, LightView::Photo).pixels() {
            let idx = palette
                .photo
                .iter()
                .position(|c| *c == pixel.0)
                .expect("preview pixel must be a measured ink");
            seen[idx] = true;
        }
        assert!(
            seen.iter().all(|v| *v),
            "demo preview should use all seven inks"
        );
    }
}
