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

/// The raw 20-bit temperature word of a checked 7-byte frame.
fn raw_temp(f: &[u8; 7]) -> u32 {
    (u32::from(f[3] & 0x0F) << 16) | (u32::from(f[4]) << 8) | u32::from(f[5])
}

fn raw_to_c(raw: u32) -> f32 {
    raw as f32 * 200.0 / 1_048_576.0 - 50.0
}

/// A raw word that never changes for this long means a frozen sensor (#91).
pub const STUCK_AFTER_S: u64 = 600;
/// This many CRC failures in a row means a bad bus or sensor (#91).
pub const MAX_CRC_FAILS: u8 = 3;
/// The AHT20's rated range; a reading outside it is a fault, not a temperature (#91).
pub const MIN_C: f32 = -40.0;
pub const MAX_C: f32 = 85.0;

pub struct Aht20<I> {
    i2c: I,
    last_raw: Option<u32>,
    /// When `last_raw` last took a new value.
    changed_at_s: u64,
    crc_fails: u8,
    last_good: Option<f32>,
}

impl<I: I2c> Aht20<I> {
    pub fn new(i2c: I) -> Self {
        Self {
            i2c,
            last_raw: None,
            changed_at_s: 0,
            crc_fails: 0,
            last_good: None,
        }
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
        self.read_raw().map(raw_to_c)
    }

    fn read_raw(&mut self) -> Result<u32, Error<I::Error>> {
        let mut f = [0u8; 7];
        self.i2c.read(ADDR, &mut f).map_err(Error::I2c)?;
        if f[0] & STATUS_BUSY != 0 {
            return Err(Error::Busy);
        }
        if crc8(&f[..6]) != f[6] {
            return Err(Error::Crc);
        }
        Ok(raw_temp(&f))
    }
}

impl<I: I2c> crate::control::Sensor for Aht20<I> {
    /// Collect the conversion started last tick, then start the next. `None` means no usable
    /// reading: a failed read (including the first call, when nothing was triggered yet), or a
    /// fault: 3 CRC failures in a row, a raw word unchanged for 10 min, or a value outside
    /// -40..85 °C. One or two CRC failures in a row repeat the last good value instead.
    fn read_c(&mut self, now_s: u64) -> Option<f32> {
        let r = self.read_raw();
        let _ = self.trigger();
        match r {
            Err(Error::Crc) => {
                self.crc_fails = self.crc_fails.saturating_add(1);
                return if self.crc_fails >= MAX_CRC_FAILS {
                    None
                } else {
                    self.last_good
                };
            }
            Err(_) => return None,
            Ok(_) => self.crc_fails = 0,
        }
        let raw = r.ok()?;
        if self.last_raw != Some(raw) {
            self.last_raw = Some(raw);
            self.changed_at_s = now_s;
        }
        let t = raw_to_c(raw);
        if now_s.saturating_sub(self.changed_at_s) >= STUCK_AFTER_S || !(MIN_C..=MAX_C).contains(&t)
        {
            return None;
        }
        self.last_good = Some(t);
        Some(t)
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

    fn ok_frame(raw: u32) -> [u8; 7] {
        frame(raw)
    }

    #[test]
    fn stuck_raw_word_for_10_min_is_no_reading() {
        use crate::control::Sensor;
        let mut s = Aht20::new(fake(ok_frame(393_216)));
        assert!(s.read_c(0).is_some());
        assert!(s.read_c(599).is_some());
        assert_eq!(s.read_c(600), None);
        assert_eq!(s.read_c(700), None);
        // One bit changes: back to normal.
        s.i2c.frame = ok_frame(393_217);
        assert!(s.read_c(701).is_some());
    }

    #[test]
    fn three_consecutive_crc_failures_is_no_reading() {
        use crate::control::Sensor;
        let mut s = Aht20::new(fake(ok_frame(393_216)));
        assert!(s.read_c(0).is_some());
        let mut bad = ok_frame(393_300);
        bad[6] ^= 1;
        s.i2c.frame = bad;
        // First two failures repeat the last good value, the third is a fault.
        assert!(s.read_c(1).is_some());
        assert!(s.read_c(2).is_some());
        assert_eq!(s.read_c(3), None);
        assert_eq!(s.read_c(4), None);
        // A good frame resets the count.
        s.i2c.frame = ok_frame(393_400);
        assert!(s.read_c(5).is_some());
        s.i2c.frame = bad;
        assert!(s.read_c(6).is_some());
    }

    #[test]
    fn out_of_range_value_is_no_reading() {
        use crate::control::Sensor;
        // raw 0 = -50 °C, raw 0xFFFFF = ~150 °C: both outside -40..85.
        assert_eq!(Aht20::new(fake(ok_frame(0))).read_c(0), None);
        assert_eq!(Aht20::new(fake(ok_frame(0xFFFFF))).read_c(0), None);
        assert!(Aht20::new(fake(ok_frame(393_216))).read_c(0).is_some());
    }
}
