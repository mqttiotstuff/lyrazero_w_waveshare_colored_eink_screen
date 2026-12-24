use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

pub struct SysfsGpio {
    value_path: PathBuf,
}

impl SysfsGpio {
    pub fn export(pin: u32, direction: &str) -> io::Result<Self> {
        let gpio_dir = PathBuf::from(format!("/sys/class/gpio/gpio{pin}"));
        if !gpio_dir.exists() {
            fs::write("/sys/class/gpio/export", pin.to_string())?;
            for _ in 0..50 {
                if gpio_dir.exists() {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        if !gpio_dir.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("GPIO {pin} did not appear in sysfs"),
            ));
        }
        fs::write(gpio_dir.join("direction"), direction)?;
        Ok(Self {
            value_path: gpio_dir.join("value"),
        })
    }

    pub fn write(&self, high: bool) -> io::Result<()> {
        let mut file = OpenOptions::new().write(true).open(&self.value_path)?;
        file.write_all(if high { b"1" } else { b"0" })?;
        Ok(())
    }

    pub fn read(&self) -> io::Result<bool> {
        let text = fs::read_to_string(&self.value_path)?;
        Ok(text.trim() == "1")
    }
}

pub fn path_exists(path: impl AsRef<Path>) -> bool {
    path.as_ref().exists()
}
