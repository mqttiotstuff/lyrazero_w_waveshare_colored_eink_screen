use crate::color::{srgb_u8_to_oklab, Oklab};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const INK_COUNT: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ink {
    Black = 0,
    White = 1,
    Green = 2,
    Blue = 3,
    Red = 4,
    Yellow = 5,
    Orange = 6,
}

impl Ink {
    pub const ALL: [Ink; INK_COUNT] = [
        Ink::Black,
        Ink::White,
        Ink::Green,
        Ink::Blue,
        Ink::Red,
        Ink::Yellow,
        Ink::Orange,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Ink::Black => "Black",
            Ink::White => "White",
            Ink::Green => "Green",
            Ink::Blue => "Blue",
            Ink::Red => "Red",
            Ink::Yellow => "Yellow",
            Ink::Orange => "Orange",
        }
    }

    /// Colour codes expected by the Waveshare (F) driver, 4 bits per pixel.
    pub fn device_code(self) -> u8 {
        match self {
            Ink::Black => 0x0,
            Ink::White => 0x1,
            Ink::Green => 0x2,
            Ink::Blue => 0x3,
            Ink::Red => 0x4,
            Ink::Yellow => 0x5,
            Ink::Orange => 0x6,
        }
    }

    /// Canonical RGB written into the PPM. `screen_sw` maps these exactly.
    pub fn device_rgb(self) -> [u8; 3] {
        match self {
            Ink::Black => [0, 0, 0],
            Ink::White => [255, 255, 255],
            Ink::Green => [0, 255, 0],
            Ink::Blue => [0, 0, 255],
            Ink::Red => [255, 0, 0],
            Ink::Yellow => [255, 255, 0],
            Ink::Orange => [255, 128, 0],
        }
    }
}

/// Palette measured from a photo of the real panel.
/// Chromatic inks and black come from the colour bars. White comes from the
/// open paper area, which is lit more evenly than the white bar on the right.
pub const MEASURED_FEEDBACK: [[u8; 3]; INK_COUNT] = [
    [43, 42, 51],    // black
    [175, 153, 146], // white
    [57, 80, 63],    // green
    [64, 66, 97],    // blue
    [110, 57, 48],   // red
    [139, 106, 61],  // yellow
    [111, 61, 53],   // orange
];

#[derive(Clone, Debug)]
pub struct Palette {
    pub preview: [[u8; 3]; INK_COUNT],
    pub oklab: [Oklab; INK_COUNT],
}

impl Default for Palette {
    fn default() -> Self {
        Self::from_preview(MEASURED_FEEDBACK)
    }
}

impl Palette {
    pub fn from_preview(preview: [[u8; 3]; INK_COUNT]) -> Self {
        let mut oklab = [Oklab::default(); INK_COUNT];
        for (i, rgb) in preview.iter().enumerate() {
            oklab[i] = srgb_u8_to_oklab(*rgb);
        }
        Self { preview, oklab }
    }

    pub fn nearest(&self, colour: Oklab) -> usize {
        self.nearest_weighted(colour, 1.0)
    }

    /// Photo matching: keep hue even when the source is brighter than the muted ink.
    pub fn nearest_photo(&self, colour: Oklab) -> usize {
        self.nearest_weighted(colour, 0.38)
    }

    pub fn nearest_weighted(&self, colour: Oklab, lightness_weight: f32) -> usize {
        let mut best = 1usize;
        let mut best_d = f32::MAX;
        for (i, ink) in self.oklab.iter().enumerate() {
            let dl = colour.l - ink.l;
            let da = colour.a - ink.a;
            let db = colour.b - ink.b;
            let d = lightness_weight * dl * dl + da * da + db * db;
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    }

    pub fn nearest_device(rgb: [u8; 3]) -> usize {
        let mut best = 1usize;
        let mut best_d = u32::MAX;
        for (i, ink) in Ink::ALL.iter().enumerate() {
            let p = ink.device_rgb();
            let dr = rgb[0] as i32 - p[0] as i32;
            let dg = rgb[1] as i32 - p[1] as i32;
            let db = rgb[2] as i32 - p[2] as i32;
            let d = (dr * dr + dg * dg + db * db) as u32;
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    }

    pub fn l_black(&self) -> f32 {
        self.oklab[Ink::Black as usize].l
    }

    pub fn l_white(&self) -> f32 {
        self.oklab[Ink::White as usize].l
    }

    pub fn max_chroma(&self) -> f32 {
        self.oklab
            .iter()
            .map(|c| c.chroma())
            .fold(0.0_f32, f32::max)
    }

    pub fn load_json(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let file: PaletteFile = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(Self::from_preview(file.as_array()?))
    }

    pub fn save_json(&self, path: &Path) -> Result<(), String> {
        let file = PaletteFile::from_palette(self);
        let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| e.to_string())
    }
}

#[derive(Serialize, Deserialize)]
struct PaletteFile {
    name: String,
    source: String,
    note: String,
    colors: PaletteColors,
}

#[derive(Serialize, Deserialize)]
struct PaletteColors {
    black: [u8; 3],
    white: [u8; 3],
    green: [u8; 3],
    blue: [u8; 3],
    red: [u8; 3],
    yellow: [u8; 3],
    orange: [u8; 3],
}

impl PaletteFile {
    fn as_array(&self) -> Result<[[u8; 3]; INK_COUNT], String> {
        Ok([
            self.colors.black,
            self.colors.white,
            self.colors.green,
            self.colors.blue,
            self.colors.red,
            self.colors.yellow,
            self.colors.orange,
        ])
    }

    fn from_palette(palette: &Palette) -> Self {
        Self {
            name: "panel-feedback".to_string(),
            source: "studio".to_string(),
            note: "Preview colours of the seven panel inks.".to_string(),
            colors: PaletteColors {
                black: palette.preview[0],
                white: palette.preview[1],
                green: palette.preview[2],
                blue: palette.preview[3],
                red: palette.preview[4],
                yellow: palette.preview[5],
                orange: palette.preview[6],
            },
        }
    }
}

pub fn ink_from_index(index: usize) -> Ink {
    Ink::ALL[index.min(INK_COUNT - 1)]
}
