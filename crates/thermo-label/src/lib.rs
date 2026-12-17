//! Per-unit Matter onboarding data (Matter spec 1.x §5.1): passcode, discriminator,
//! 11/21-digit manual pairing code, `MT:` QR payload (base38), SVG label, factory data file.

use qrcode::{Color, EcLevel, QrCode};
use std::fmt::Write;

pub const MAX_PASSCODE: u32 = 99_999_998;

/// Passcodes the spec forbids (§5.1.7.1) besides 0 and > 99999998.
const INVALID_PASSCODES: [u32; 11] = [
    11_111_111, 22_222_222, 33_333_333, 44_444_444, 55_555_555, 66_666_666, 77_777_777, 88_888_888,
    99_999_999, 12_345_678, 87_654_321,
];

pub fn passcode_is_valid(p: u32) -> bool {
    (1..=MAX_PASSCODE).contains(&p) && !INVALID_PASSCODES.contains(&p)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    InvalidPasscode(u32),
    InvalidDiscriminator(u16),
}

/// Rendezvous bits: 4 = on IP network (Matter over Wi-Fi/Ethernet).
pub const DISCOVERY_ON_NETWORK: u8 = 1 << 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Onboarding {
    pub vendor_id: u16,
    pub product_id: u16,
    pub passcode: u32,
    /// 12 bits.
    pub discriminator: u16,
    /// 0 = standard commissioning flow.
    pub flow: u8,
    pub discovery: u8,
}

impl Onboarding {
    pub fn new(
        vendor_id: u16,
        product_id: u16,
        passcode: u32,
        discriminator: u16,
    ) -> Result<Self, Error> {
        if !passcode_is_valid(passcode) {
            return Err(Error::InvalidPasscode(passcode));
        }
        if discriminator > 0xFFF {
            return Err(Error::InvalidDiscriminator(discriminator));
        }
        Ok(Self {
            vendor_id,
            product_id,
            passcode,
            discriminator,
            flow: 0,
            discovery: DISCOVERY_ON_NETWORK,
        })
    }

    /// Draw a random valid passcode/discriminator from `rng` (any u32 source).
    pub fn random(vendor_id: u16, product_id: u16, mut rng: impl FnMut() -> u32) -> Self {
        let passcode = loop {
            let p = rng() % (MAX_PASSCODE + 1);
            if passcode_is_valid(p) {
                break p;
            }
        };
        let disc = (rng() & 0xFFF) as u16;
        Self::new(vendor_id, product_id, passcode, disc).unwrap()
    }

    /// 11-digit manual code (no vendor/product), or 21-digit when `long`.
    pub fn manual_code(&self, long: bool) -> String {
        let short_disc = (self.discriminator >> 8) as u32;
        let d1 = (short_disc >> 2) | if long { 1 << 2 } else { 0 };
        let d2 = ((short_disc & 3) << 14) | (self.passcode & 0x3FFF);
        let d3 = self.passcode >> 14;
        let mut s = format!("{d1}{d2:05}{d3:04}");
        if long {
            let _ = write!(s, "{:05}{:05}", self.vendor_id, self.product_id);
        }
        let c = verhoeff_check_char(&s);
        s.push(c);
        s
    }

    /// `MT:` + base38 of the 88-bit payload.
    pub fn qr_payload(&self) -> String {
        let mut v: u128 = 0;
        let mut pos = 0;
        let mut put = |val: u128, bits: u32| {
            v |= val << pos;
            pos += bits;
        };
        put(0, 3); // version
        put(self.vendor_id as u128, 16);
        put(self.product_id as u128, 16);
        put(self.flow as u128, 2);
        put(self.discovery as u128, 8);
        put(self.discriminator as u128, 12);
        put(self.passcode as u128, 27);
        put(0, 4); // padding
        let bytes: Vec<u8> = (0..11).map(|i| (v >> (8 * i)) as u8).collect();
        format!("MT:{}", base38(&bytes))
    }
}

const B38: &[u8; 38] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-.";

pub fn base38(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut n = 0u32;
        for (i, b) in chunk.iter().enumerate() {
            n |= (*b as u32) << (8 * i);
        }
        let chars = [0, 2, 4, 5][chunk.len()];
        for _ in 0..chars {
            out.push(B38[(n % 38) as usize] as char);
            n /= 38;
        }
    }
    out
}

fn verhoeff_check_char(digits: &str) -> char {
    const D: [[u8; 10]; 10] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 2, 3, 4, 0, 6, 7, 8, 9, 5],
        [2, 3, 4, 0, 1, 7, 8, 9, 5, 6],
        [3, 4, 0, 1, 2, 8, 9, 5, 6, 7],
        [4, 0, 1, 2, 3, 9, 5, 6, 7, 8],
        [5, 9, 8, 7, 6, 0, 4, 3, 2, 1],
        [6, 5, 9, 8, 7, 1, 0, 4, 3, 2],
        [7, 6, 5, 9, 8, 2, 1, 0, 4, 3],
        [8, 7, 6, 5, 9, 3, 2, 1, 0, 4],
        [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    ];
    const P: [[u8; 10]; 8] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 5, 7, 6, 2, 8, 3, 0, 9, 4],
        [5, 8, 0, 3, 7, 9, 6, 1, 4, 2],
        [8, 9, 1, 6, 0, 4, 3, 5, 2, 7],
        [9, 4, 5, 3, 1, 2, 6, 8, 7, 0],
        [4, 2, 8, 6, 5, 7, 3, 9, 0, 1],
        [2, 7, 9, 3, 8, 0, 6, 4, 1, 5],
        [7, 0, 4, 6, 9, 1, 3, 2, 5, 8],
    ];
    const INV: [u8; 10] = [0, 4, 3, 2, 1, 5, 6, 7, 8, 9];
    let mut c = 0u8;
    for (i, ch) in digits.bytes().rev().enumerate() {
        c = D[c as usize][P[(i + 1) % 8][(ch - b'0') as usize] as usize];
    }
    (b'0' + INV[c as usize]) as char
}

/// Label size in millimetres.
#[derive(Debug, Clone, Copy)]
pub struct LabelSize {
    pub w: f32,
    pub h: f32,
}

impl Default for LabelSize {
    /// Lid interior (enclosure/case.scad, depth 30): 120x92 outer, wall 2 -> 116x88 inside.
    /// The LED light pipe (0,+30) and reset pinhole (0,-30) bound the free strip at
    /// +-28.5 mm in y, so the label is 60x50: 3.5 mm clear of both, centred on the lid.
    fn default() -> Self {
        Self { w: 60.0, h: 50.0 }
    }
}

/// SVG with physical mm dimensions; QR on top, manual code and serial below.
pub fn label_svg(o: &Onboarding, serial: &str, size: LabelSize) -> String {
    let qr = QrCode::with_error_correction_level(o.qr_payload(), EcLevel::M).expect("qr");
    let n = qr.width();
    let quiet = 2usize;
    let side = size.w.min(size.h - 10.0) - 2.0; // QR box incl. quiet zone
    let m = side / (n + 2 * quiet) as f32;
    let x0 = (size.w - side) / 2.0 + quiet as f32 * m;
    let y0 = 1.0 + quiet as f32 * m;
    let mut path = String::new();
    for y in 0..n {
        for x in 0..n {
            if qr[(x, y)] == Color::Dark {
                let _ = write!(
                    path,
                    "M{:.3} {:.3}h{m:.3}v{m:.3}h-{m:.3}z",
                    x0 + x as f32 * m,
                    y0 + y as f32 * m
                );
            }
        }
    }
    let code = o.manual_code(false);
    let pretty = format!("{}-{}-{}", &code[..4], &code[4..7], &code[7..]);
    let cx = size.w / 2.0;
    let ty = 1.0 + side + 3.5;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\n\
<rect width=\"{w}\" height=\"{h}\" fill=\"#fff\"/>\n<path d=\"{path}\" fill=\"#000\"/>\n\
<g font-family=\"monospace\" text-anchor=\"middle\" fill=\"#000\">\n\
<text x=\"{cx}\" y=\"{ty:.2}\" font-size=\"3.4\" font-weight=\"bold\">{pretty}</text>\n\
<text x=\"{cx}\" y=\"{ty2:.2}\" font-size=\"2.2\">{serial}</text>\n</g>\n</svg>\n",
        w = size.w,
        h = size.h,
        ty2 = ty + 3.5,
    )
}

/// SPAKE2+ verifier parameters (Matter spec 3.10, 3.9): PBKDF2-HMAC-SHA256 over the
/// passcode as 4 little-endian bytes -> 80 bytes; w0 = first 40 (big-endian) mod n,
/// w1 = last 40 mod n; W0 = w0, L = w1*P on P-256.
pub const PBKDF2_ITERATIONS: u32 = 1000; // spec range 1000..=100000
pub const SALT_LEN: usize = 32; // spec range 16..=32

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verifier {
    pub salt: Vec<u8>,
    pub iterations: u32,
    /// w0, 32 bytes big-endian.
    pub w0: [u8; 32],
    /// L, 65-byte uncompressed SEC1 point.
    pub l: [u8; 65],
}

fn reduce40(b: &[u8]) -> p256::Scalar {
    use p256::Scalar;
    b.iter().fold(Scalar::ZERO, |a, &x| {
        a * Scalar::from(256u64) + Scalar::from(x as u64)
    })
}

pub fn verifier(passcode: u32, salt: &[u8], iterations: u32) -> Verifier {
    use p256::{ProjectivePoint, elliptic_curve::sec1::ToEncodedPoint};
    let mut out = [0u8; 80];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(&passcode.to_le_bytes(), salt, iterations, &mut out);
    let w0 = reduce40(&out[..40]);
    let w1 = reduce40(&out[40..]);
    let l = (ProjectivePoint::GENERATOR * w1)
        .to_affine()
        .to_encoded_point(false);
    Verifier {
        salt: salt.to_vec(),
        iterations,
        w0: w0.to_bytes().into(),
        l: l.as_bytes().try_into().unwrap(),
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Factory data file, format `thermo-factory-v1`: UTF-8, one `key=value` per line, `#` comments.
pub fn factory_data(o: &Onboarding, serial: &str, v: &Verifier) -> String {
    format!(
        "# thermo-factory-v1\nformat=thermo-factory-v1\nserial={serial}\nvendor_id={}\nproduct_id={}\n\
discriminator={}\npasscode={:08}\nmanual_code={}\nqr_payload={}\n\
spake2p_salt={}\nspake2p_iterations={}\nspake2p_w0={}\nspake2p_l={}\n",
        o.vendor_id,
        o.product_id,
        o.discriminator,
        o.passcode,
        o.manual_code(false),
        o.qr_payload(),
        hex(&v.salt),
        v.iterations,
        hex(&v.w0),
        hex(&v.l)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vectors from connectedhomeip src/setup_payload/tests (TestHelpers.h, TestManualCode.cpp).
    fn default_payload() -> Onboarding {
        let mut o = Onboarding::new(12, 1, 2048, 128).unwrap();
        o.discovery = 1; // SoftAP, as in the upstream default payload
        o
    }

    fn manual(vid: u16, pid: u16, flow: u8) -> Onboarding {
        let mut o = Onboarding::new(vid, pid, 12345679, 2560).unwrap();
        o.flow = flow;
        o
    }

    #[test]
    fn verifier_vector() {
        // connectedhomeip spake2p tool defaults: passcode 20202021, salt "SPAKE2P Key Salt", 1000 iterations;
        // verifier = w0 || L, base64 as printed by the tool / used in the test commissioning data.
        let v = verifier(20202021, b"SPAKE2P Key Salt", 1000);
        let mut all = v.w0.to_vec();
        all.extend_from_slice(&v.l);
        let b64 = "uWFwqugDNGiEck/po7KHwwMwwqZgN10XuyBajPGuyzUEV/iree4lOrao5GuwnlQ65CJzbeUB49s31EH+NEkg0JVI5MGCQGMMT/SRPFNRODm3wH/MBiehuFc6FJ/NH6Rmzw==";
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let (mut acc, mut bits, mut dec) = (0u32, 0, Vec::new());
        for c in b64.bytes().filter(|&c| c != b'=') {
            acc = (acc << 6) | A.iter().position(|&a| a == c).unwrap() as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                dec.push((acc >> bits) as u8);
            }
        }
        assert_eq!(all, dec);
    }

    #[test]
    fn qr_vector() {
        assert_eq!(default_payload().qr_payload(), "MT:M5L90MP500K64J00000");
    }

    #[test]
    fn manual_vectors() {
        // Upstream literals exclude the trailing Verhoeff digit; check it is the last char.
        let short = manual(0, 0, 0).manual_code(false);
        assert_eq!(&short[..10], "2412950753");
        assert_eq!(short.len(), 11);
        let long = manual(45367, 14526, 2).manual_code(true);
        assert_eq!(&long[..20], "64129507534536714526");
        assert_eq!(long.len(), 21);
        let long0 = manual(1, 1, 2).manual_code(true);
        assert_eq!(&long0[..20], "64129507530000100001");
        // check digit validates: appending it to the body makes Verhoeff of the whole string 0
        for c in [&short, &long, &long0] {
            assert_eq!(
                verhoeff_check_char(&c[..c.len() - 1]),
                c.chars().last().unwrap()
            );
        }
    }

    #[test]
    fn verhoeff_known() {
        assert_eq!(verhoeff_check_char("236"), '3');
        assert_eq!(verhoeff_check_char("12345"), '1');
    }

    #[test]
    fn rejects_invalid_passcodes() {
        for p in [
            0,
            11111111,
            22222222,
            99999999,
            12345678,
            87654321,
            100_000_000,
        ] {
            assert_eq!(Onboarding::new(1, 1, p, 0), Err(Error::InvalidPasscode(p)));
        }
        assert!(Onboarding::new(1, 1, 99_999_998, 4095).is_ok());
        assert_eq!(
            Onboarding::new(1, 1, 5, 4096),
            Err(Error::InvalidDiscriminator(4096))
        );
    }

    #[test]
    fn random_always_valid() {
        let mut s = 1u32;
        let mut rng = || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            s
        };
        for _ in 0..20000 {
            let o = Onboarding::random(1, 1, &mut rng);
            assert!(passcode_is_valid(o.passcode) && o.discriminator <= 0xFFF);
        }
    }

    #[test]
    fn label_fits_and_has_qr() {
        let svg = label_svg(&default_payload(), "TH-0001", LabelSize::default());
        let c = default_payload().manual_code(false);
        let pretty = format!("{}-{}-{}", &c[..4], &c[4..7], &c[7..]);
        assert!(svg.contains("width=\"60mm\"") && svg.contains(&pretty));
        assert!(svg.contains("TH-0001"));
        assert!(
            factory_data(
                &default_payload(),
                "TH-0001",
                &verifier(2048, b"0123456789abcdef", 1000)
            )
            .contains("passcode=00002048")
        );
    }
}
