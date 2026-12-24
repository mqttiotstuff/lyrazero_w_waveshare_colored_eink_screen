use std::fs::File;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::fd::AsRawFd;

const SPI_IOC_WR_MODE: libc::c_ulong = 0x4001_6b01;
const SPI_IOC_WR_BITS_PER_WORD: libc::c_ulong = 0x4001_6b03;
const SPI_IOC_WR_MAX_SPEED_HZ: libc::c_ulong = 0x4004_6b04;
const CHUNK: usize = 4096;

pub struct SpiDev {
    file: File,
}

impl SpiDev {
    pub fn open(path: &str, speed_hz: u32) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        let fd = file.as_raw_fd();
        let mode: u8 = 0;
        let bits: u8 = 8;
        ioctl_write(fd, SPI_IOC_WR_MODE, &mode)?;
        ioctl_write(fd, SPI_IOC_WR_BITS_PER_WORD, &bits)?;
        ioctl_write(fd, SPI_IOC_WR_MAX_SPEED_HZ, &speed_hz)?;
        Ok(Self { file })
    }

    pub fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        for chunk in data.chunks(CHUNK) {
            self.file.write_all(chunk)?;
        }
        Ok(())
    }
}

fn ioctl_write<T>(fd: i32, request: libc::c_ulong, value: &T) -> io::Result<()> {
    let rc = unsafe { libc::ioctl(fd, request, value as *const T) };
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
