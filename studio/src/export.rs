use crate::palette::{ink_from_index, Ink};
use crate::{HEIGHT, WIDTH};
use image::{ImageFormat, RgbImage};
use std::io::Cursor;
use std::path::Path;

pub fn write_ppm(path: &Path, device: &RgbImage) -> Result<(), String> {
    std::fs::write(path, ppm_bytes(device)?).map_err(|e| e.to_string())
}

/// The PPM file in memory, as written for the panel and sent to the device.
pub fn ppm_bytes(device: &RgbImage) -> Result<Vec<u8>, String> {
    if device.width() != WIDTH || device.height() != HEIGHT {
        return Err(format!(
            "PPM must be {WIDTH}x{HEIGHT}, got {}x{}",
            device.width(),
            device.height()
        ));
    }
    let mut out = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
    for pixel in device.pixels() {
        out.extend(canonical_or_nearest([pixel[0], pixel[1], pixel[2]]));
    }
    Ok(out)
}

pub fn write_png(path: &Path, img: &RgbImage) -> Result<(), String> {
    img.save(path).map_err(|e| e.to_string())
}

pub fn png_bytes(img: &RgbImage) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

pub fn pack_4bit(indices: &[u8]) -> Result<Vec<u8>, String> {
    if indices.len() != (WIDTH * HEIGHT) as usize {
        return Err("index buffer is not 800x480".to_string());
    }
    let mut packed = vec![0u8; indices.len() / 2];
    for (i, pair) in indices.as_chunks::<2>().0.iter().enumerate() {
        let left = ink_from_index(pair[0] as usize).device_code();
        let right = ink_from_index(pair[1] as usize).device_code();
        packed[i] = (left << 4) | right;
    }
    Ok(packed)
}

fn canonical_or_nearest(rgb: [u8; 3]) -> [u8; 3] {
    for ink in Ink::ALL {
        if ink.device_rgb() == rgb {
            return rgb;
        }
    }
    let mut best = Ink::White.device_rgb();
    let mut best_d = u32::MAX;
    for ink in Ink::ALL {
        let p = ink.device_rgb();
        let d = dist2(rgb, p);
        if d < best_d {
            best_d = d;
            best = p;
        }
    }
    best
}

fn dist2(a: [u8; 3], b: [u8; 3]) -> u32 {
    let dr = a[0] as i32 - b[0] as i32;
    let dg = a[1] as i32 - b[1] as i32;
    let db = a[2] as i32 - b[2] as i32;
    (dr * dr + dg * dg + db * db) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn ppm_header_and_size() {
        let img = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb(Ink::Orange.device_rgb()));
        let path = std::env::temp_dir().join("epd-studio-test.ppm");
        write_ppm(&path, &img).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let header = b"P6\n800 480\n255\n";
        assert!(bytes.starts_with(header));
        assert_eq!(bytes.len(), header.len() + (WIDTH * HEIGHT * 3) as usize);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pack_two_pixels_per_byte() {
        let mut indices = vec![Ink::White as u8; (WIDTH * HEIGHT) as usize];
        indices[0] = Ink::Black as u8;
        indices[1] = Ink::Orange as u8;
        let packed = pack_4bit(&indices).unwrap();
        assert_eq!(packed.len(), 192_000);
        assert_eq!(packed[0], 0x06);
    }
}
