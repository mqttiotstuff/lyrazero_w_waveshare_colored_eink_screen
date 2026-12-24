//! Command line and window of the desktop application.

use crate::app::StudioApp;
use crate::mcp;
use epd_studio::export::write_ppm;
use epd_studio::palette::{InkSource, LightView, Palette};
use epd_studio::pipeline::{
    calibration_chart, detect_workflow, export_ppm_and_preview, process_fitted, StudioSettings,
    Workflow,
};
use epd_studio::prep::{fit_source, load_rgb, FitMode};
use epd_studio::score::auto_fit;
use std::env;
use std::path::PathBuf;
use std::process;

pub fn main() {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("convert") => {
            if let Err(err) = convert_cli(args.collect()) {
                eprintln!("error: {err}");
                process::exit(1);
            }
        }
        Some("chart") => {
            let path = args
                .next()
                .unwrap_or_else(|| "calibration_800x480.ppm".into());
            if let Err(err) = write_ppm(PathBuf::from(&path).as_path(), &calibration_chart()) {
                eprintln!("error: {err}");
                process::exit(1);
            }
            println!("wrote {path}");
        }
        Some("--mcp") => {
            if let Err(err) = mcp::run_stdio() {
                eprintln!("error: {err}");
                process::exit(1);
            }
        }
        Some("--help") | Some("-h") => print_help(),
        Some(other) => {
            eprintln!("unknown argument: {other}");
            print_help();
            process::exit(1);
        }
        None => {
            if let Err(err) = run_gui() {
                eprintln!("error: {err}");
                process::exit(1);
            }
        }
    }
}

fn run_gui() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1100.0, 720.0])
            .with_title("E-Paper studio"),
        ..Default::default()
    };
    eframe::run_native(
        "epd-studio",
        options,
        Box::new(|cc| Ok(Box::new(StudioApp::new(cc)))),
    )
}

fn convert_cli(args: Vec<String>) -> Result<(), String> {
    let mut input = None;
    let mut ppm = None;
    let mut preview = None;
    let mut palette_path = None;
    let mut mode = "auto".to_string();
    let mut view = LightView::Photo;
    let mut inks = None;
    let mut fit_tones = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--input" | "-i" => {
                i += 1;
                input = args.get(i).cloned();
            }
            "--ppm" | "-o" => {
                i += 1;
                ppm = args.get(i).cloned();
            }
            "--preview" => {
                i += 1;
                preview = args.get(i).cloned();
            }
            "--palette" => {
                i += 1;
                palette_path = args.get(i).cloned();
            }
            "--mode" => {
                i += 1;
                mode = args
                    .get(i)
                    .cloned()
                    .ok_or("convert --mode needs auto, designed or photograph")?;
            }
            "--view" => {
                i += 1;
                view = match args.get(i).map(String::as_str) {
                    Some("photo") => LightView::Photo,
                    Some("eye") => LightView::Eye,
                    Some("beside-white") => LightView::BesideWhite,
                    _ => return Err("convert --view needs photo, eye or beside-white".into()),
                };
            }
            "--inks" => {
                i += 1;
                inks = Some(match args.get(i).map(String::as_str) {
                    Some("datasheet") => InkSource::Datasheet,
                    Some("photo") => InkSource::Photo,
                    _ => return Err("convert --inks needs datasheet or photo".into()),
                });
            }
            "--auto-fit" => fit_tones = true,
            other => return Err(format!("unknown convert argument: {other}")),
        }
        i += 1;
    }

    let input = PathBuf::from(input.ok_or("convert needs --input")?);
    let ppm = PathBuf::from(ppm.ok_or("convert needs --ppm")?);
    let mut palette = if let Some(path) = palette_path {
        Palette::load_json(PathBuf::from(path).as_path())?
    } else {
        Palette::default()
    };
    if let Some(source) = inks {
        palette = palette.with_source(source);
    }
    let src = load_rgb(&input)?;
    let mut settings = StudioSettings::default();
    settings.workflow = match mode.as_str() {
        "auto" => detect_workflow(&src, &settings.prep),
        "designed" => Workflow::Designed,
        "photograph" | "photo" => Workflow::Photograph,
        other => {
            return Err(format!(
                "unknown mode {other}: use auto, designed or photograph"
            ))
        }
    };
    if settings.workflow == Workflow::Designed {
        settings.prep.fit = FitMode::Contain;
    }
    let fitted = fit_source(&src, &settings.prep);
    if fit_tones && settings.workflow == Workflow::Photograph {
        (settings.prep, settings.dither.shadows) = auto_fit(&fitted, &palette, &settings.prep);
        println!(
            "auto fit: shadows {:.2}, gamma {:.2}, contrast {:.2}, saturation {:.2}",
            settings.dither.shadows,
            settings.prep.gamma,
            settings.prep.contrast,
            settings.prep.saturation
        );
    }
    let prepared = process_fitted(fitted, &palette, &settings);
    println!(
        "colour distance {:.3}, detail kept {:.0} %",
        prepared.score.colour,
        prepared.score.detail * 100.0
    );
    export_ppm_and_preview(
        &prepared,
        &palette,
        view,
        &ppm,
        preview.as_ref().map(PathBuf::from).as_deref(),
    )?;
    println!("wrote {} ({})", ppm.display(), settings.workflow.label());
    if let Some(preview) = preview {
        println!("wrote {preview}");
    }
    Ok(())
}

fn print_help() {
    println!(
        "\
E-Paper studio

  epd-studio
      Open the desktop application.

  epd-studio convert --input picture.jpg --ppm out.ppm [--preview out.png] [--palette palettes/panel_feedback.json] [--mode auto|designed|photograph] [--auto-fit] [--view photo|eye|beside-white] [--inks datasheet|photo]
      Prepare a designed image or a photograph and write an 800 x 480 PPM for screen_sw.
      Default mode is auto: seven-colour artwork stays solid, other pictures are dithered.
      --auto-fit searches the tone settings that bring the panel closest to the picture.
      --view chooses the light for the preview PNG. It never changes the PPM.

  epd-studio chart [calibration_800x480.ppm]
      Write a chart for measuring the inks from a photo.

  epd-studio --mcp
      Run the embedded GUI test MCP server on stdin/stdout.
      Tools: gui_launch, gui_status, gui_inspect, gui_elements, gui_activate, gui_view, gui_open, gui_export.
"
    );
}
