//! Score the archived OKLab model and the current studio on the same pictures.
//!
//! Both are judged the same way: the dots each one chose, seen through the current
//! ink reflectances. This is a calculation, not a measurement of the panel.
//!
//!     cargo run --release -- OUTPUT_FOLDER picture...

use epd_old::pipeline as old;
use epd_studio::dither::DitherResult;
use epd_studio::export::write_png;
use epd_studio::palette::{InkSource, LightView, Palette};
use epd_studio::pipeline::{process_fitted, StudioSettings};
use epd_studio::prep::{fit_source, load_rgb, resize_linear, PrepSettings};
use epd_studio::score::{auto_fit, score};
use std::path::{Path, PathBuf};

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().ok_or("usage: epd-compare OUTPUT_FOLDER picture...")?);
    let palette = Palette::default();
    for source in [InkSource::Datasheet, InkSource::Photo] {
        println!("{source:?} inks reach {:.1} % of the sRGB codes", reach(&palette.with_source(source)));
    }
    println!("\n| Picture | Version | Colour distance | Detail kept | Cost |\n| --- | --- | --- | --- | --- |");
    for path in args {
        let path = Path::new(&path);
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let src = load_rgb(path)?;
        let fitted = fit_source(&src, &PrepSettings::default());
        let report = |version: &str, result: &DitherResult| {
            let s = score(&fitted, &result.reflected(&palette));
            println!("| `{name}` | {version} | {:.3} | {:.0} % | {:.4} |", s.colour, s.detail * 100.0, s.cost);
        };

        let settings = old::StudioSettings { workflow: old::Workflow::Photograph, ..Default::default() };
        let before = old::process_image(&src, &Default::default(), &settings).result;
        let before = DitherResult { indices: before.indices, device: before.device };
        report("Old model", &before);

        let mut settings = StudioSettings::default();
        for shadows in [0.0, 0.5, 1.0] {
            settings.dither.shadows = shadows;
            let result = process_fitted(fitted.clone(), &palette, &settings).result;
            report(&format!("New, shadow detail {shadows}"), &result);
        }
        (settings.prep, settings.dither.shadows) = auto_fit(&fitted, &palette, &settings.prep);
        let after = process_fitted(fitted.clone(), &palette, &settings).result;
        report(
            &format!(
                "New, Auto fit: shadow {:.2}, gamma {:.2}, contrast {:.2}, saturation {:.2}",
                settings.dither.shadows, settings.prep.gamma, settings.prep.contrast, settings.prep.saturation
            ),
            &after,
        );

        // Picture, old, new, side by side, reduced by averaging light.
        let parts = [fitted.clone(), before.preview(&palette, LightView::Eye), after.preview(&palette, LightView::Eye)]
            .map(|img| resize_linear(&img, 400, 240, image::imageops::FilterType::Triangle));
        let sheet = image::RgbImage::from_fn(1220, 240, |x, y| {
            let (part, at) = ((x / 410) as usize, x % 410);
            if at < 400 { *parts[part].get_pixel(at, y) } else { image::Rgb([255; 3]) }
        });
        write_png(&folder.join(format!("compare_{name}.png")), &sheet)?;
    }
    Ok(())
}

/// Share of the sRGB codes, relative to white, that a mix of the inks can match.
fn reach(palette: &Palette) -> f32 {
    let steps = 52;
    let light = |v: usize| epd_studio::color::srgb_to_linear(v as f32 / (steps - 1) as f32);
    let inside = (0..steps * steps * steps)
        .filter(|i| palette.gamut.contains([light(i / steps / steps), light(i / steps % steps), light(i % steps)]))
        .count();
    inside as f32 * 100.0 / (steps * steps * steps) as f32
}
