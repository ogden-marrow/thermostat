//! 3-digit 7-segment display (DS1, FJ3361AH, common cathode), multiplexed straight from the ESP32-C6.
//!
//! Segment lines a..g, dp drive the anodes through 1 k resistors (R17..R24, ~1.3 mA per lit segment);
//! digit lines DIG1..3 sink the cathodes (low = on). One digit is on at a time. Each digit's slot is split
//! into [`SUBSLOTS`] sub-slots, and the digit is lit for `brightness` of them, so brightness is a duty cycle.
//! The default is dim on purpose: the board's LEDs must not warm the air the NTC reads (docs/design-review-revd.md).

/// Segment bits: bit 0 = a ... bit 6 = g, bit 7 = dp.
pub type Segments = u8;

pub const DIGITS: usize = 3;
/// Sub-slots per digit slot; brightness counts how many of them are lit (0 = off).
pub const SUBSLOTS: u8 = 8;
/// Default brightness, in sub-slots of [`SUBSLOTS`]: 4/8 of 1/3 duty, ~0.2 mA per segment on average
/// (under 10 mW for the whole display).
pub const DEFAULT_BRIGHTNESS: u8 = 4;

const DP: Segments = 0x80;
const MINUS: Segments = 0x40;
const DIGIT: [Segments; 10] = [0x3F, 0x06, 0x5B, 0x4F, 0x66, 0x6D, 0x7D, 0x07, 0x7F, 0x6F];

/// Shown when there is no (fresh) reading, or the value does not fit.
pub const DASHES: [Segments; DIGITS] = [MINUS; DIGITS];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Fahrenheit,
    Celsius,
}

/// Display pattern for a temperature, left digit first.
///
/// Fahrenheit: whole degrees, -99..=999. Celsius: one decimal from -9.9 to 99.9, else whole degrees
/// down to -99. Anything else, or no reading, shows `---`.
pub fn render(temp_c: Option<f32>, unit: Unit) -> [Segments; DIGITS] {
    let Some(c) = temp_c.filter(|t| t.is_finite()) else {
        return DASHES;
    };
    match unit {
        Unit::Fahrenheit => whole(round(c * 9.0 / 5.0 + 32.0)),
        Unit::Celsius => {
            let tenths = round(c * 10.0);
            if (-99..=999).contains(&tenths) {
                tenth(tenths)
            } else {
                whole(round(c))
            }
        }
    }
}

fn round(v: f32) -> i32 {
    // no_std: no f32::round
    if v >= 0.0 {
        (v + 0.5) as i32
    } else {
        (v - 0.5) as i32
    }
}

/// Right-aligned integer, leading blanks, minus sign in front.
fn whole(n: i32) -> [Segments; DIGITS] {
    if !(-99..=999).contains(&n) {
        return DASHES;
    }
    let mut out = [0; DIGITS];
    let mut m = n.unsigned_abs();
    for i in (0..DIGITS).rev() {
        out[i] = DIGIT[(m % 10) as usize];
        m /= 10;
        if m == 0 {
            if n < 0 {
                out[i - 1] = MINUS; // i >= 1: n >= -99 has at most two digits
            }
            break;
        }
    }
    out
}

/// Tenths with the decimal point on the middle digit: 21.5 -> "21.5", 5.0 -> " 5.0", -3.2 -> "-3.2".
fn tenth(t: i32) -> [Segments; DIGITS] {
    let m = t.unsigned_abs();
    let tens = m / 100;
    let mut out = [
        0,
        DIGIT[(m / 10 % 10) as usize] | DP,
        DIGIT[(m % 10) as usize],
    ];
    if t < 0 {
        out[0] = MINUS;
    } else if tens > 0 {
        out[0] = DIGIT[tens as usize];
    }
    out
}

/// What the pins should show for one sub-slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drive {
    /// Segment lines (bit = high).
    pub segments: Segments,
    /// Digit to switch on (its line low); `None` = all digits off.
    pub digit: Option<usize>,
}

/// Multiplexer state. Call [`Mux::step`] at a fixed rate; at 500 us a full frame takes 12 ms (83 Hz).
pub struct Mux {
    frame: [Segments; DIGITS],
    brightness: u8,
    slot: u8,
}

impl Default for Mux {
    fn default() -> Self {
        Self::new()
    }
}

impl Mux {
    pub const fn new() -> Self {
        Self {
            frame: DASHES,
            brightness: DEFAULT_BRIGHTNESS,
            slot: 0,
        }
    }

    pub fn show(&mut self, frame: [Segments; DIGITS]) {
        self.frame = frame;
    }

    /// 0 (off) ..= [`SUBSLOTS`] (full); larger values are clamped.
    pub fn set_brightness(&mut self, b: u8) {
        self.brightness = b.min(SUBSLOTS);
    }

    pub fn step(&mut self) -> Drive {
        let digit = (self.slot / SUBSLOTS) as usize;
        let sub = self.slot % SUBSLOTS;
        self.slot = (self.slot + 1) % (SUBSLOTS * DIGITS as u8);
        if sub < self.brightness && self.frame[digit] != 0 {
            Drive {
                segments: self.frame[digit],
                digit: Some(digit),
            }
        } else {
            Drive {
                segments: 0,
                digit: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(f: [Segments; DIGITS]) -> std::string::String {
        f.iter()
            .map(|&s| {
                let ch = match s & !DP {
                    0 => ' ',
                    MINUS => '-',
                    d => (b'0' + DIGIT.iter().position(|&x| x == d).unwrap() as u8) as char,
                };
                if s & DP != 0 {
                    std::format!("{ch}.")
                } else {
                    std::format!("{ch}")
                }
            })
            .collect()
    }

    #[test]
    fn fahrenheit_is_default_and_whole() {
        assert_eq!(Unit::default(), Unit::Fahrenheit);
        assert_eq!(text(render(Some(22.2), Unit::Fahrenheit)), " 72");
        assert_eq!(text(render(Some(37.8), Unit::Fahrenheit)), "100");
        assert_eq!(text(render(Some(-1.0), Unit::Fahrenheit)), " 30");
        assert_eq!(text(render(Some(-20.0), Unit::Fahrenheit)), " -4");
        assert_eq!(text(render(Some(-40.0), Unit::Fahrenheit)), "-40");
    }

    #[test]
    fn celsius_shows_tenths() {
        assert_eq!(text(render(Some(21.46), Unit::Celsius)), "21.5");
        assert_eq!(text(render(Some(5.0), Unit::Celsius)), " 5.0");
        assert_eq!(text(render(Some(0.04), Unit::Celsius)), " 0.0");
        assert_eq!(text(render(Some(-3.2), Unit::Celsius)), "-3.2");
        assert_eq!(text(render(Some(99.94), Unit::Celsius)), "99.9");
        assert_eq!(text(render(Some(-12.0), Unit::Celsius)), "-12");
        assert_eq!(text(render(Some(150.0), Unit::Celsius)), "150");
    }

    #[test]
    fn no_or_bad_reading_shows_dashes() {
        assert_eq!(render(None, Unit::Fahrenheit), DASHES);
        assert_eq!(render(Some(f32::NAN), Unit::Celsius), DASHES);
        assert_eq!(render(Some(600.0), Unit::Fahrenheit), DASHES);
        assert_eq!(render(Some(-80.0), Unit::Fahrenheit), DASHES);
    }

    #[test]
    fn mux_scans_each_digit_for_brightness_subslots() {
        let mut m = Mux::new();
        m.show([DIGIT[1], DIGIT[2], DIGIT[3]]);
        m.set_brightness(3);
        let frame: std::vec::Vec<Drive> =
            (0..SUBSLOTS as usize * DIGITS).map(|_| m.step()).collect();
        for d in 0..DIGITS {
            let lit = frame[d * SUBSLOTS as usize..(d + 1) * SUBSLOTS as usize]
                .iter()
                .filter(|x| x.digit == Some(d))
                .count();
            assert_eq!(lit, 3);
        }
        // never two digits at once, and segments are off whenever no digit is on
        assert!(frame.iter().all(|x| x.digit.is_some() || x.segments == 0));
        // wraps around
        assert_eq!(m.step().digit, Some(0));
    }

    #[test]
    fn brightness_clamps_and_zero_is_dark() {
        let mut m = Mux::new();
        m.show([DIGIT[8] | DP; DIGITS]);
        m.set_brightness(0);
        assert!((0..48).all(|_| m.step().digit.is_none()));
        m.set_brightness(200);
        assert!((0..24).all(|_| m.step().digit.is_some()));
    }

    #[test]
    fn blank_digit_is_not_driven() {
        let mut m = Mux::new();
        m.set_brightness(SUBSLOTS);
        m.show(render(Some(22.2), Unit::Fahrenheit)); // " 72"
        assert!((0..8).all(|_| m.step().digit.is_none()));
        assert_eq!(m.step().digit, Some(1));
    }
}
