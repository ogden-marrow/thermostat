//! AHT20 temperature/humidity sensor over blocking I²C (`embedded-hal`).
//!
//! Non-blocking by design: [`Aht20::trigger`] starts a conversion and [`Aht20::read`] fetches it
//! at least 80 ms later (the control loop calls them one second apart), so no delay is needed.

use embedded_hal::i2c::I2c;

pub const ADDR: u8 = 0x38;
const CMD_INIT: [u8; 3] = [0xBE, 0x08, 0x00];
const CMD_TRIGGER: [u8; 3] = [0xAC, 0x33, 0x00];
const STATUS_BUSY: u8 = 0x80;
const STATUS_CALIBRATED: u8 = 0x08;

#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    I2c(E),
    /// Conversion still running when read.
    Busy,
    /// CRC of the 7-byte frame did not match.
    Crc,
}

/// CRC-8, polynomial 0x31, init 0xFF (AHT20 datasheet §5.4.4).
pub fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0xFFu8;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x31
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Temperature in °C from a checked 7-byte frame.
fn temp_c(f: &[u8; 7]) -> f32 {
    let raw = (u32::from(f[3] & 0x0F) << 16) | (u32::from(f[4]) << 8) | u32::from(f[5]);
    raw as f32 * 200.0 / 1_048_576.0 - 50.0
}

pub struct Aht20<I> {
    i2c: I,
}

impl<I: I2c> Aht20<I> {
    pub fn new(i2c: I) -> Self {
        Self { i2c }
    }

    /// Load the calibration if the sensor reports it missing. Call once after the 100 ms power-up
    /// wait; a failure just leaves the sensor reporting faults.
    pub fn init(&mut self) -> Result<(), Error<I::Error>> {
        let mut status = [0u8];
        self.i2c
            .write_read(ADDR, &[0x71], &mut status)
            .map_err(Error::I2c)?;
        if status[0] & STATUS_CALIBRATED == 0 {
            self.i2c.write(ADDR, &CMD_INIT).map_err(Error::I2c)?;
        }
        Ok(())
    }

    pub fn trigger(&mut self) -> Result<(), Error<I::Error>> {
        self.i2c.write(ADDR, &CMD_TRIGGER).map_err(Error::I2c)
    }

    /// Temperature of the conversion started by the last [`trigger`](Self::trigger).
    pub fn read(&mut self) -> Result<f32, Error<I::Error>> {
        let mut f = [0u8; 7];
        self.i2c.read(ADDR, &mut f).map_err(Error::I2c)?;
        if f[0] & STATUS_BUSY != 0 {
            return Err(Error::Busy);
        }
        if crc8(&f[..6]) != f[6] {
            return Err(Error::Crc);
        }
        Ok(temp_c(&f))
    }
}

impl<I: I2c> crate::control::Sensor for Aht20<I> {
    /// Collect the conversion started last tick, then start the next. A failure (including the
    /// very first call, when nothing was triggered yet) reads as `None`.
    fn read_c(&mut self) -> Option<f32> {
        let t = self.read().ok();
        let _ = self.trigger();
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_hal::i2c::{ErrorKind, ErrorType, Operation};
    use std::{vec, vec::Vec};

    /// Replays one canned read frame and records writes.
    struct Fake {
        frame: [u8; 7],
        status: u8,
        writes: Vec<Vec<u8>>,
        fail: bool,
    }
    impl ErrorType for Fake {
        type Error = ErrorKind;
    }
    impl I2c for Fake {
        fn transaction(&mut self, addr: u8, ops: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
            assert_eq!(addr, ADDR);
            if self.fail {
                return Err(ErrorKind::Other);
            }
            for op in ops {
                match op {
                    Operation::Write(w) => self.writes.push(w.to_vec()),
                    Operation::Read(r) if r.len() == 7 => r.copy_from_slice(&self.frame),
                    Operation::Read(r) => r[0] = self.status,
                }
            }
            Ok(())
        }
    }

    fn frame(raw_t: u32) -> [u8; 7] {
        let mut f = [
            0x1C,
            0x80,
            0x00,
            0x80 | ((raw_t >> 16) as u8 & 0x0F),
            (raw_t >> 8) as u8,
            raw_t as u8,
            0,
        ];
        f[6] = crc8(&f[..6]);
        f
    }
    fn fake(frame: [u8; 7]) -> Fake {
        Fake {
            frame,
            status: 0x18,
            writes: Vec::new(),
            fail: false,
        }
    }

    #[test]
    fn crc_matches_datasheet_vectors() {
        assert_eq!(crc8(&[]), 0xFF);
        // Same parameters as CRC-8/NRSC-5; its published check value for "123456789" is 0xF7.
        assert_eq!(crc8(b"123456789"), 0xF7);
    }

    #[test]
    fn converts_known_temperatures() {
        // raw 0x80000 (half scale) = 50 °C; raw 0x40000 = 0 °C.
        let mut s = Aht20::new(fake(frame(0x80000)));
        assert!((s.read().unwrap() - 50.0).abs() < 0.001);
        let mut s = Aht20::new(fake(frame(0x40000)));
        assert!((s.read().unwrap() - 0.0).abs() < 0.001);
        // 25 °C -> raw = 75/200 * 2^20.
        let mut s = Aht20::new(fake(frame(393_216)));
        assert!((s.read().unwrap() - 25.0).abs() < 0.001);
    }

    #[test]
    fn rejects_bad_crc_and_busy() {
        let mut f = frame(0x60000);
        f[6] ^= 1;
        assert_eq!(Aht20::new(fake(f)).read(), Err(Error::Crc));
        let mut f = frame(0x60000);
        f[0] |= 0x80;
        f[6] = crc8(&f[..6]);
        assert_eq!(Aht20::new(fake(f)).read(), Err(Error::Busy));
    }

    #[test]
    fn bus_error_is_reported() {
        let mut d = fake(frame(0));
        d.fail = true;
        assert_eq!(Aht20::new(d).read(), Err(Error::I2c(ErrorKind::Other)));
    }

    #[test]
    fn trigger_and_init_send_datasheet_commands() {
        let mut s = Aht20::new(fake(frame(0)));
        s.trigger().unwrap();
        assert_eq!(s.i2c.writes, [[0xAC, 0x33, 0x00]]);
        // Calibrated: init sends nothing but the status query.
        s.i2c.writes.clear();
        s.init().unwrap();
        assert_eq!(s.i2c.writes, [[0x71]]);
        // Uncalibrated: init also sends 0xBE 0x08 0x00.
        s.i2c.writes.clear();
        s.i2c.status = 0x00;
        s.init().unwrap();
        assert_eq!(s.i2c.writes, [vec![0x71], vec![0xBE, 0x08, 0x00]]);
    }
}
