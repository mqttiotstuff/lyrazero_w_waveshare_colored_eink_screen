use crate::color::{
    cielab_to_linear_srgb, linear_to_oklab, linear_to_srgb_u8, srgb_u8_to_linear, Oklab,
};
use crate::gamut::GamutMap;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::Arc;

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

/// How each ink looks in the panel photo `20261224_102932.jpg`, corrected for the
/// uneven light: every ink is divided by the paper brightness at its own position,
/// then shown under the light of the open paper. It includes glare and the
/// rendering of the phone, so it is a look, not a measurement of the ink.
pub const PHOTO_LOOK: [[u8; 3]; INK_COUNT] = [
    [56, 52, 64],    // black
    [175, 153, 146], // white
    [68, 93, 85],    // green
    [74, 71, 105],   // blue
    [134, 67, 60],   // red
    [170, 120, 74],  // yellow
    [141, 73, 63],   // orange
];

/// L*a*b* of each ink from the panel datasheet, section 8-1 (spectrophotometer,
/// 45 degree light, sensor facing the panel). White reflects 41 % of the light.
pub const DATASHEET_LAB: [[f32; 3]; INK_COUNT] = [
    [17.6, 8.3, -8.9],
    [70.6, -0.4, 2.4],
    [38.3, -26.0, 13.4],
    [28.0, 9.2, -25.0],
    [37.6, 35.9, 17.4],
    [65.5, -6.7, 46.4],
    [44.4, 30.0, 24.9],
];

/// Which measurement decides the ink reflectances used to choose dots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InkSource {
    Datasheet,
    Photo,
}

/// Light under which the panel is drawn on the monitor. The panel only reflects
/// light, so its colours have no meaning until a light is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightView {
    /// The room and camera of the panel photo.
    Photo,
    /// The eye has adapted to the panel, so its paper looks white.
    Eye,
    /// The panel beside a perfect white sheet under the same light.
    BesideWhite,
}

impl LightView {
    pub const ALL: [LightView; 3] = [LightView::Eye, LightView::Photo, LightView::BesideWhite];

    pub fn label(self) -> &'static str {
        match self {
            LightView::Eye => "As the eye sees it (paper looks white)",
            LightView::Photo => "As photographed",
            LightView::BesideWhite => "Beside a white sheet (true darkness)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Palette {
    /// Look of each ink in the panel photo, sRGB.
    pub photo: [[u8; 3]; INK_COUNT],
    /// Instrument values, L*a*b*.
    pub lab: [[f32; 3]; INK_COUNT],
    pub source: InkSource,
    /// Fraction of the light sent back by each ink, relative to the paper, in
    /// linear RGB. White is 1, 1, 1.
    pub reflectance: [[f32; 3]; INK_COUNT],
    /// Same colours in OKLab, for perceptual comparisons.
    pub oklab: [Oklab; INK_COUNT],
    pub gamut: Arc<GamutMap>,
}

impl Default for Palette {
    fn default() -> Self {
        Self::new(PHOTO_LOOK, DATASHEET_LAB, InkSource::Datasheet)
    }
}

impl Palette {
    pub fn new(photo: [[u8; 3]; INK_COUNT], lab: [[f32; 3]; INK_COUNT], source: InkSource) -> Self {
        let absolute = match source {
            InkSource::Datasheet => lab.map(cielab_to_linear_srgb),
            InkSource::Photo => photo.map(srgb_u8_to_linear),
        };
        let white = absolute[Ink::White as usize];
        let reflectance =
            absolute.map(|ink| std::array::from_fn(|c| ink[c].max(0.0) / white[c].max(1e-4)));
        Self {
            photo,
            lab,
            source,
            reflectance,
            oklab: reflectance.map(linear_to_oklab),
            gamut: Arc::new(GamutMap::new(&reflectance)),
        }
    }

    pub fn with_photo(&self, photo: [[u8; 3]; INK_COUNT]) -> Self {
        Self::new(photo, self.lab, self.source)
    }

    pub fn with_source(&self, source: InkSource) -> Self {
        Self::new(self.photo, self.lab, source)
    }

    /// Monitor colour of each ink under the chosen light.
    pub fn screen_colours(&self, view: LightView) -> [[u8; 3]; INK_COUNT] {
        match view {
            LightView::Photo => self.photo,
            LightView::Eye => self.reflectance.map(linear_to_srgb_u8),
            LightView::BesideWhite => {
                let white = cielab_to_linear_srgb(self.lab[Ink::White as usize]);
                self.reflectance
                    .map(|ink| linear_to_srgb_u8(std::array::from_fn(|c| ink[c] * white[c])))
            }
        }
    }

    /// Ink that looks closest to a colour, both relative to white.
    pub fn nearest(&self, colour: Oklab) -> usize {
        (0..INK_COUNT)
            .min_by(|a, b| {
                let d = |i: &usize| colour.dist2(self.oklab[*i]);
                d(a).total_cmp(&d(b))
            })
            .unwrap_or(Ink::White as usize)
    }

    /// Ink that sends back the closest amount of light. Used while spreading
    /// error, where the remainder has to stay a quantity of light.
    pub fn nearest_reflectance(&self, light: [f32; 3]) -> usize {
        let mut best = 0;
        let mut best_d = f32::MAX;
        for (i, ink) in self.reflectance.iter().enumerate() {
            let d = (0..3).map(|c| (light[c] - ink[c]).powi(2)).sum::<f32>();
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

    pub fn load_json(path: &Path) -> Result<Self, String> {
        Self::from_json(&fs::read(path).map_err(|e| e.to_string())?)
    }

    pub fn from_json(text: &[u8]) -> Result<Self, String> {
        let file: PaletteFile = serde_json::from_slice(text).map_err(|e| e.to_string())?;
        let photo = file.colors.into_array();
        // Older files hold only photo colours: use those for the inks as well.
        Ok(match file.lab {
            Some(lab) => Self::new(photo, lab.into_array(), InkSource::Datasheet),
            None => Self::new(photo, DATASHEET_LAB, InkSource::Photo),
        })
    }

    pub fn save_json(&self, path: &Path) -> Result<(), String> {
        fs::write(path, self.to_json()?).map_err(|e| e.to_string())
    }

    pub fn to_json(&self) -> Result<String, String> {
        let file = PaletteFile::from_palette(self);
        serde_json::to_string_pretty(&file).map_err(|e| e.to_string())
    }
}

#[derive(Serialize, Deserialize)]
struct PaletteFile {
    name: String,
    source: String,
    note: String,
    /// Look in the panel photo, sRGB.
    colors: PerInk<[u8; 3]>,
    /// Instrument L*a*b*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lab: Option<PerInk<[f32; 3]>>,
}

#[derive(Serialize, Deserialize)]
struct PerInk<T> {
    black: T,
    white: T,
    green: T,
    blue: T,
    red: T,
    yellow: T,
    orange: T,
}

impl<T> PerInk<T> {
    fn into_array(self) -> [T; INK_COUNT] {
        [
            self.black,
            self.white,
            self.green,
            self.blue,
            self.red,
            self.yellow,
            self.orange,
        ]
    }

    fn from_array(values: [T; INK_COUNT]) -> Self {
        let [black, white, green, blue, red, yellow, orange] = values;
        Self {
            black,
            white,
            green,
            blue,
            red,
            yellow,
            orange,
        }
    }
}

impl PaletteFile {
    fn from_palette(palette: &Palette) -> Self {
        Self {
            name: "panel-feedback".to_string(),
            source: "studio".to_string(),
            note: "colors: look of each ink in the panel photo, sRGB. lab: instrument L*a*b*, used to choose inks.".to_string(),
            colors: PerInk::from_array(palette.photo),
            lab: (palette.source == InkSource::Datasheet).then(|| PerInk::from_array(palette.lab)),
        }
    }
}

pub fn ink_from_index(index: usize) -> Ink {
    Ink::ALL[index.min(INK_COUNT - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datasheet_and_shipped_file_agree_with_the_code() {
        let palette = Palette::default();
        let white = cielab_to_linear_srgb(DATASHEET_LAB[1]);
        // The datasheet gives 41 % reflectance for white.
        assert!((white[1] - 0.41).abs() < 0.02, "{white:?}");
        assert_eq!(palette.screen_colours(LightView::Eye)[1], [255, 255, 255]);

        let path = Path::new("palettes/panel_feedback.json");
        let file = Palette::load_json(path).expect("shipped palette");
        assert_eq!(file.photo, PHOTO_LOOK);
        assert_eq!(file.lab, DATASHEET_LAB);
        assert_eq!(file.source, InkSource::Datasheet);
    }

    #[test]
    fn a_file_without_lab_uses_its_photo_colours() {
        let path = std::env::temp_dir().join(format!("epd-palette-{}.json", std::process::id()));
        let palette = Palette::default().with_source(InkSource::Photo);
        palette.save_json(&path).unwrap();
        let loaded = Palette::load_json(&path).unwrap();
        let _ = fs::remove_file(&path);
        assert_eq!(loaded.source, InkSource::Photo);
        assert_eq!(loaded.photo, palette.photo);
        assert_eq!(loaded.reflectance, palette.reflectance);
    }
}
