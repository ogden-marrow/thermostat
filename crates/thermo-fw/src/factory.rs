//! Per-unit data written by `thermo-label` (`thermo-factory-v1`, docs/label.md) into the `fctry` flash
//! partition: pairing codes, and the owner's temperature calibration.

/// Largest factory file read from flash.
pub const MAX_LEN: usize = 1024;
/// A calibration larger than this is a typo or a broken sensor, not a trim.
pub const MAX_OFFSET_C: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factory {
    pub discriminator: u16,
    pub passcode: u32,
    /// Added to every room reading, °C.
    pub temp_offset_c: f32,
}

/// Parse the partition's bytes. The text ends at the first erased (0xFF) or zero byte.
/// `None` if the partition is blank or any field that matters is missing or out of range.
pub fn parse(raw: &[u8]) -> Option<Factory> {
    let end = raw
        .iter()
        .position(|b| matches!(b, 0 | 0xFF))
        .unwrap_or(raw.len());
    let text = core::str::from_utf8(&raw[..end]).ok()?;
    let get = |key: &str| {
        text.lines()
            .filter_map(|l| l.split_once('='))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim())
    };
    if get("format") != Some("thermo-factory-v1") {
        return None;
    }
    let discriminator = get("discriminator")?.parse().ok().filter(|d| *d < 4096)?;
    let passcode = get("passcode")?
        .parse()
        .ok()
        .filter(|p| (1..=99_999_998).contains(p))?;
    let temp_offset_c = match get("temp_offset_c") {
        None => 0.0,
        Some(v) => v
            .parse()
            .ok()
            .filter(|o: &f32| (-MAX_OFFSET_C..=MAX_OFFSET_C).contains(o))?,
    };
    Some(Factory {
        discriminator,
        passcode,
        temp_offset_c,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::format;

    const OK: &str =
        "# unit\nformat=thermo-factory-v1\nserial=TH-0001\ndiscriminator=2560\npasscode=00345679\n";

    #[test]
    fn parses_and_defaults_the_offset() {
        let mut raw = [0xFFu8; MAX_LEN];
        raw[..OK.len()].copy_from_slice(OK.as_bytes());
        let f = parse(&raw).unwrap();
        assert_eq!(
            (f.discriminator, f.passcode, f.temp_offset_c),
            (2560, 345679, 0.0)
        );
        let f = parse(format!("{OK}temp_offset_c=-1.25\n").as_bytes()).unwrap();
        assert_eq!(f.temp_offset_c, -1.25);
    }

    #[test]
    fn rejects_blank_and_bad() {
        assert_eq!(parse(&[0xFF; 64]), None);
        assert_eq!(parse(b""), None);
        for (from, to) in [
            ("2560", "4096"),
            ("00345679", "0"),
            ("00345679", "abc"),
            ("factory-v1", "factory-v2"),
        ] {
            assert_eq!(parse(OK.replace(from, to).as_bytes()), None, "{to}");
        }
        for bad in ["nan", "9", "x"] {
            assert_eq!(parse(format!("{OK}temp_offset_c={bad}\n").as_bytes()), None);
        }
    }
}
