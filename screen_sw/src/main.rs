mod epd7in3f;
mod gpio;
mod http;
mod spi;

use epd7in3f::{pack_rgb, Epd7in3f, HEIGHT, WIDTH};
use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};
use std::env;
use std::io;
use std::path::Path;
use std::process;

const SPI_DEV: &str = "/dev/spidev0.0";
const RST_GPIO: u32 = 3;
const DC_GPIO: u32 = 11;
const BUSY_GPIO: u32 = 12;
const SPI_HZ: u32 = 4_000_000;
const DEFAULT_ADDRESS: &str = "0.0.0.0:8080";

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let first = args.next();
    if first.as_deref() == Some("serve") {
        let address = args.next().unwrap_or_else(|| DEFAULT_ADDRESS.to_string());
        return http::serve(&address, show);
    }

    let image_path = first.unwrap_or_else(|| "assets/demo.png".to_string());
    println!("loading {image_path}");
    let packed = load_packed(Path::new(&image_path))?;
    show(&packed)?;
    println!("done");
    Ok(())
}

/// Refresh the panel with a packed picture, then put it to sleep.
fn show(packed: &[u8]) -> io::Result<()> {
    if !gpio::path_exists(SPI_DEV) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{SPI_DEV} is missing. Enable SPI0 first: luckfox-config spi enable 0 --sclk 8 --mosi 6 --miso 7 --cs 10 --speed 4000000"),
        ));
    }

    println!("opening SPI {SPI_DEV}, RST={RST_GPIO} DC={DC_GPIO} BUSY={BUSY_GPIO}");
    let mut epd = Epd7in3f::open(SPI_DEV, RST_GPIO, DC_GPIO, BUSY_GPIO, SPI_HZ)?;

    println!("sending image, refresh takes about 35 s");
    let shown = epd.init().and_then(|()| epd.display(packed));

    // Staying powered damages the panel, so it sleeps even after a failure.
    println!("sleeping panel");
    let slept = epd.sleep();
    shown.and(slept)
}

fn load_packed(path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let rgb = fit_panel(image::open(path)?);
    Ok(pack_rgb(rgb.as_raw(), rgb.width(), rgb.height())?)
}

fn fit_panel(img: DynamicImage) -> RgbImage {
    let img = if img.width() == WIDTH && img.height() == HEIGHT {
        img
    } else if img.width() == HEIGHT && img.height() == WIDTH {
        img.rotate90()
    } else {
        img.resize_exact(WIDTH, HEIGHT, FilterType::Triangle)
    };
    img.to_rgb8()
}
