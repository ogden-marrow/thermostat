use std::{fs, io::Read, path::PathBuf, process::exit};
use thermo_label::{
    LabelSize, Onboarding, PBKDF2_ITERATIONS, SALT_LEN, factory_data, label_svg, verifier,
};

const USAGE: &str = "usage: thermo-label --out DIR [--count N] [--start-serial N] [--prefix TH-] \
[--vendor-id 0xFFF1] [--product-id 0x8001] [--size WxH_mm]\n\
Writes <serial>.svg and <serial>.factory per unit, plus index.csv (keep it private: contains passcodes).";

fn main() {
    let mut a = std::env::args().skip(1);
    let (mut out, mut count, mut start, mut prefix) = (None, 1u32, 1u32, "TH-".to_string());
    let (mut vid, mut pid, mut size) = (0xFFF1u16, 0x8001u16, LabelSize::default());
    let num = |s: String| -> u32 {
        let r = s
            .strip_prefix("0x")
            .map_or(s.parse(), |h| u32::from_str_radix(h, 16));
        r.unwrap_or_else(|_| {
            eprintln!("bad number {s}");
            exit(2)
        })
    };
    while let Some(k) = a.next() {
        let mut v = || {
            a.next().unwrap_or_else(|| {
                eprintln!("{USAGE}");
                exit(2)
            })
        };
        match k.as_str() {
            "--out" => out = Some(PathBuf::from(v())),
            "--count" => count = num(v()),
            "--start-serial" => start = num(v()),
            "--prefix" => prefix = v(),
            "--vendor-id" => vid = num(v()) as u16,
            "--product-id" => pid = num(v()) as u16,
            "--size" => {
                let s = v();
                let (w, h) = s.split_once('x').unwrap_or_else(|| {
                    eprintln!("{USAGE}");
                    exit(2)
                });
                size = LabelSize {
                    w: w.parse().expect("width"),
                    h: h.parse().expect("height"),
                };
            }
            _ => {
                eprintln!("{USAGE}");
                exit(2)
            }
        }
    }
    let Some(out) = out else {
        eprintln!("{USAGE}");
        exit(2)
    };
    fs::create_dir_all(&out).expect("create out dir");
    let mut rnd = fs::File::open("/dev/urandom").expect("/dev/urandom");
    let mut rng = move || {
        let mut b = [0u8; 4];
        rnd.read_exact(&mut b).unwrap();
        u32::from_le_bytes(b)
    };
    let mut index = String::from("serial,discriminator,passcode,manual_code,qr_payload\n");
    for i in 0..count {
        let serial = format!("{prefix}{:04}", start + i);
        let o = Onboarding::random(vid, pid, &mut rng);
        let mut salt = [0u8; SALT_LEN];
        for c in salt.chunks_mut(4) {
            c.copy_from_slice(&rng().to_le_bytes());
        }
        let v = verifier(o.passcode, &salt, PBKDF2_ITERATIONS);
        fs::write(
            out.join(format!("{serial}.svg")),
            label_svg(&o, &serial, size),
        )
        .unwrap();
        fs::write(
            out.join(format!("{serial}.factory")),
            factory_data(&o, &serial, &v),
        )
        .unwrap();
        index += &format!(
            "{serial},{},{:08},{},{}\n",
            o.discriminator,
            o.passcode,
            o.manual_code(false),
            o.qr_payload()
        );
    }
    fs::write(out.join("index.csv"), index).unwrap();
}
