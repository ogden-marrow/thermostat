//! `thermo-sim [scenario] [--csv]`: run closed-loop scenarios and print a summary, or one scenario as CSV.

use thermo_core::Config;
use thermo_sim::{Room, run, scenarios};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let csv = args.iter().any(|a| a == "--csv");
    let pick = args.iter().find(|a| !a.starts_with("--"));
    let room = Room::default();
    let cfg = Config::default();
    for sc in scenarios()
        .iter()
        .filter(|s| pick.is_none_or(|p| p == s.name))
    {
        let r = run(&room, cfg, sc);
        if csv {
            println!("t_s,indoor_c,sensed_c,outdoor_c,w1,y1,g");
            for s in &r.samples {
                println!(
                    "{},{:.2},{:.2},{:.2},{},{},{}",
                    s.t_s,
                    s.indoor_c,
                    s.sensed_c,
                    s.outdoor_c,
                    s.out.w1 as u8,
                    s.out.y1 as u8,
                    s.out.g as u8
                );
            }
            continue;
        }
        let settled: Vec<f64> = r
            .samples
            .iter()
            .skip(r.samples.len() / 4)
            .map(|s| s.indoor_c)
            .collect();
        let (lo, hi) = settled
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        println!(
            "{:15} indoor {:5.2}..{:5.2} °C  heat {:3} cycles {:5.1} h  cool {:3} cycles {:5.1} h  min cool on/off {:?}/{:?} s  both-on {}  on-in-fault {} s",
            sc.name,
            lo,
            hi,
            r.heat_cycles,
            r.heat_on_s as f64 / 3600.0,
            r.cool_cycles,
            r.cool_on_s as f64 / 3600.0,
            r.shortest_cool_on_s,
            r.shortest_cool_off_s,
            r.both_on_ever,
            r.on_during_fault_s
        );
    }
}
