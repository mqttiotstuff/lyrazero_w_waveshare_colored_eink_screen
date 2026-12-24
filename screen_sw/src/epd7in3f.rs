//! Waveshare 7.3inch e-Paper (F) driver.
//! Sequence taken from the official `epd7in3f` demo.

use crate::gpio::SysfsGpio;
use crate::spi::SpiDev;
use std::io;
use std::thread;
use std::time::{Duration, Instant};

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 480;
pub const BUFFER_LEN: usize = (WIDTH as usize * HEIGHT as usize) / 2;

pub const BLACK: u8 = 0x0;
pub const WHITE: u8 = 0x1;
pub const GREEN: u8 = 0x2;
pub const BLUE: u8 = 0x3;
pub const RED: u8 = 0x4;
pub const YELLOW: u8 = 0x5;
pub const ORANGE: u8 = 0x6;

const PALETTE: [(u8, [u8; 3]); 7] = [
    (BLACK, [0, 0, 0]),
    (WHITE, [255, 255, 255]),
    (GREEN, [0, 255, 0]),
    (BLUE, [0, 0, 255]),
    (RED, [255, 0, 0]),
    (YELLOW, [255, 255, 0]),
    (ORANGE, [255, 128, 0]),
];

pub struct Epd7in3f {
    spi: SpiDev,
    rst: SysfsGpio,
    dc: SysfsGpio,
    busy: SysfsGpio,
}

impl Epd7in3f {
    pub fn open(spi_path: &str, rst: u32, dc: u32, busy: u32, speed_hz: u32) -> io::Result<Self> {
        Ok(Self {
            spi: SpiDev::open(spi_path, speed_hz)?,
            rst: SysfsGpio::export(rst, "out")?,
            dc: SysfsGpio::export(dc, "out")?,
            busy: SysfsGpio::export(busy, "in")?,
        })
    }

    pub fn init(&mut self) -> io::Result<()> {
        self.reset()?;
        self.wait_idle(Duration::from_secs(5))?;
        thread::sleep(Duration::from_millis(30));

        self.command(0xAA)?;
        self.data(&[0x49, 0x55, 0x20, 0x08, 0x09, 0x18])?;

        self.command(0x01)?;
        self.data(&[0x3F, 0x00, 0x32, 0x2A, 0x0E, 0x2A])?;

        self.command(0x00)?;
        self.data(&[0x5F, 0x69])?;

        self.command(0x03)?;
        self.data(&[0x00, 0x54, 0x00, 0x44])?;

        self.command(0x05)?;
        self.data(&[0x40, 0x1F, 0x1F, 0x2C])?;

        self.command(0x06)?;
        self.data(&[0x6F, 0x1F, 0x1F, 0x22])?;

        self.command(0x08)?;
        self.data(&[0x6F, 0x1F, 0x1F, 0x22])?;

        self.command(0x13)?;
        self.data(&[0x00, 0x04])?;

        self.command(0x30)?;
        self.data(&[0x3C])?;

        self.command(0x41)?;
        self.data(&[0x00])?;

        self.command(0x50)?;
        self.data(&[0x3F])?;

        self.command(0x60)?;
        self.data(&[0x02, 0x00])?;

        self.command(0x61)?;
        self.data(&[0x03, 0x20, 0x01, 0xE0])?;

        self.command(0x82)?;
        self.data(&[0x1E])?;

        self.command(0x84)?;
        self.data(&[0x00])?;

        self.command(0x86)?;
        self.data(&[0x00])?;

        self.command(0xE3)?;
        self.data(&[0x2F])?;

        self.command(0xE0)?;
        self.data(&[0x00])?;

        self.command(0xE6)?;
        self.data(&[0x00])?;
        Ok(())
    }

    pub fn display(&mut self, packed: &[u8]) -> io::Result<()> {
        if packed.len() != BUFFER_LEN {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("expected {BUFFER_LEN} packed bytes, got {}", packed.len()),
            ));
        }
        self.command(0x10)?;
        self.data(packed)?;
        self.turn_on()?;
        Ok(())
    }

    pub fn sleep(&mut self) -> io::Result<()> {
        self.command(0x07)?;
        self.data(&[0xA5])?;
        thread::sleep(Duration::from_secs(2));
        Ok(())
    }

    fn reset(&mut self) -> io::Result<()> {
        self.rst.write(true)?;
        thread::sleep(Duration::from_millis(20));
        self.rst.write(false)?;
        thread::sleep(Duration::from_millis(2));
        self.rst.write(true)?;
        thread::sleep(Duration::from_millis(20));
        Ok(())
    }

    fn turn_on(&mut self) -> io::Result<()> {
        self.command(0x04)?;
        self.wait_idle(Duration::from_secs(20))?;

        self.command(0x12)?;
        self.data(&[0x00])?;
        self.wait_idle(Duration::from_secs(90))?;

        self.command(0x02)?;
        self.data(&[0x00])?;
        self.wait_idle(Duration::from_secs(20))?;
        Ok(())
    }

    fn command(&mut self, cmd: u8) -> io::Result<()> {
        self.dc.write(false)?;
        self.spi.write_all(&[cmd])
    }

    fn data(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.dc.write(true)?;
        self.spi.write_all(bytes)
    }

    fn wait_idle(&self, timeout: Duration) -> io::Result<()> {
        let start = Instant::now();
        while !self.busy.read()? {
            if start.elapsed() > timeout {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "BUSY stayed low: panel did not become idle",
                ));
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

pub fn pack_rgb(rgb: &[u8], width: u32, height: u32) -> io::Result<Vec<u8>> {
    if width != WIDTH || height != HEIGHT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("image must be {WIDTH}x{HEIGHT}, got {width}x{height}"),
        ));
    }
    if rgb.len() != (WIDTH * HEIGHT * 3) as usize {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "RGB buffer size does not match 800x480",
        ));
    }

    let mut packed = vec![0u8; BUFFER_LEN];
    for (i, pair) in rgb.chunks_exact(6).enumerate() {
        let left = nearest_color([pair[0], pair[1], pair[2]]);
        let right = nearest_color([pair[3], pair[4], pair[5]]);
        packed[i] = (left << 4) | right;
    }
    Ok(packed)
}

fn nearest_color(pixel: [u8; 3]) -> u8 {
    let mut best = WHITE;
    let mut best_dist = u32::MAX;
    for (code, rgb) in PALETTE {
        let dist = channel_dist(pixel[0], rgb[0])
            + channel_dist(pixel[1], rgb[1])
            + channel_dist(pixel[2], rgb[2]);
        if dist < best_dist {
            best_dist = dist;
            best = code;
        }
    }
    best
}

fn channel_dist(a: u8, b: u8) -> u32 {
    let d = a as i32 - b as i32;
    (d * d) as u32
}
