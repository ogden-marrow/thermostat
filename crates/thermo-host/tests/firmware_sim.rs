//! The real firmware image, in Espressif's QEMU: a Matter controller pairs with it and drives it, then copies
//! of the paired flash go through sensor faults, stalls, hangs and power cuts. The image runs 50 control
//! ticks ("seconds") per real second; the watchdogs run in real time.
//!
//! Needs QEMU and the image, so it is ignored by default. Run it with `tools/sim/test.sh`.

use core::num::NonZeroU8;
use core::pin::pin;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, Ipv6Addr, UdpSocket};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration as Std, Instant};

use rs_matter::Matter;
use rs_matter::crypto::test_only_crypto;
use rs_matter::dm::clusters::app::thermostat::{RelayStateBitmap, SystemModeEnum};
use rs_matter::dm::clusters::decl::thermostat::ThermostatClient;
use rs_matter::dm::devices::test::{TEST_DEV_ATT, TEST_DEV_COMM, TEST_DEV_DET};
use rs_matter::error::Error;
use rs_matter::sc::ExchangeInitiator as _;
use rs_matter::transport::network::{NoNetwork, SocketAddrV6};
use rs_matter::utils::futures::{Either, select};
use rs_matter::utils::init::InitMaybeUninit;
use rs_matter::utils::timers::{Duration, Timer};
use static_cell::StaticCell;

mod common;
use common::{DEVICE_NODE_ID, commission, stub_resolver};

const EP: u16 = 1;

/// One `S` line from the firmware.
#[derive(Clone, Debug, Default)]
struct Status {
    tick: u64,
    heat: bool,
    cool: bool,
    running: String,
    digits: String,
}

/// What the emulated sensor does.
#[derive(Clone, Copy)]
enum Sensor {
    /// Room temperature, °C, with the millivolt of noise a real converter has.
    Room(f32),
    /// The same voltage forever.
    Stuck(u16),
    /// The converter fails.
    Dead,
}

struct Sim {
    child: Child,
    tx: std::os::unix::net::UnixStream,
    lines: Arc<Mutex<Vec<Status>>>,
    sensor: Arc<Mutex<Sensor>>,
    log: PathBuf,
}

fn mv(c: f32) -> u16 {
    let r = 10_000.0 * (3950.0 * (1.0 / (c + 273.15) - 1.0 / 298.15)).exp();
    (3300.0 * r / (r + 10_000.0)).round() as u16
}

impl Sim {
    /// Power on with this flash. `port`: where the Matter port shows up on this machine.
    fn boot(flash: &Path, port: u16, sensor: Sensor) -> Self {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = flash.parent().unwrap();
        let sock = dir.join(format!("u{n}.sock"));
        let log = dir.join(format!("boot{n}.log"));
        let _ = std::fs::remove_file(&sock);
        let listener = UnixListener::bind(&sock).unwrap();
        let child = Command::new(std::env::var("QEMU").unwrap_or("qemu-system-riscv32".into()))
            .args(["-M", "esp32c6", "-display", "none", "-monitor", "none"])
            // A reset inside QEMU upsets the boot ROM, so a reset ends the process and the test boots again.
            .arg("-no-reboot")
            .args([
                "-drive",
                &format!("file={},if=mtd,format=raw", flash.display()),
            ])
            .args([
                "-nic",
                &format!("user,model=open_eth,hostfwd=udp:127.0.0.1:{port}-:5540"),
            ])
            .args(["-serial", &format!("file:{}", log.display())])
            .args(["-serial", &format!("unix:{}", sock.display())])
            .stderr(Stdio::null())
            .spawn()
            .expect("QEMU not found: see tools/sim/test.sh");
        let (stream, _) = listener.accept().unwrap();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sensor = Arc::new(Mutex::new(sensor));
        {
            let (lines, rx) = (lines.clone(), stream.try_clone().unwrap());
            std::thread::spawn(move || {
                for l in BufReader::new(rx).split(b'\n').map_while(Result::ok) {
                    let l = String::from_utf8_lossy(&l).into_owned();
                    let f: Vec<_> = l.split_whitespace().collect();
                    let ["S", tick, out, running, digits] = f[..] else {
                        continue;
                    };
                    lines.lock().unwrap().push(Status {
                        tick: tick.parse().unwrap_or(0),
                        heat: out.starts_with('1'),
                        cool: out[1..].starts_with('1'),
                        running: running.into(),
                        digits: digits.into(),
                    });
                }
            });
            let (sensor, mut tx) = (sensor.clone(), stream.try_clone().unwrap());
            std::thread::spawn(move || {
                for i in 0u16.. {
                    let s = match *sensor.lock().unwrap() {
                        Sensor::Room(c) => format!("m{}\n", mv(c) + i % 2),
                        Sensor::Stuck(v) => format!("m{v}\n"),
                        Sensor::Dead => "x\n".into(),
                    };
                    if tx.write_all(s.as_bytes()).is_err() {
                        return;
                    }
                    std::thread::sleep(Std::from_millis(100));
                }
            });
        }
        Self {
            child,
            tx: stream,
            lines,
            sensor,
            log,
        }
    }

    fn sensor(&self, s: Sensor) {
        *self.sensor.lock().unwrap() = s;
    }
    fn send(&mut self, s: &str) {
        self.tx.write_all(format!("{s}\n").as_bytes()).unwrap();
    }
    fn last(&self) -> Status {
        self.lines
            .lock()
            .unwrap()
            .last()
            .cloned()
            .unwrap_or_default()
    }
    fn log(&self) -> String {
        String::from_utf8_lossy(&std::fs::read(&self.log).unwrap_or_default()).into_owned()
    }

    /// Wait for a status line that passes; panics with the log after `secs`.
    fn wait(&mut self, what: &str, secs: u64, ok: impl Fn(&Status) -> bool) -> Status {
        let t = Instant::now();
        loop {
            let s = self.last();
            if ok(&s) {
                return s;
            }
            if t.elapsed() > Std::from_secs(secs) || self.child.try_wait().unwrap().is_some() {
                panic!("waiting for {what}: last {s:?}\n{}", tail(&self.log()));
            }
            std::thread::sleep(Std::from_millis(10));
        }
    }

    /// Wait for the chip to reset itself; returns how long that took.
    fn wait_reset(&mut self, what: &str, secs: u64) -> Std {
        let t = Instant::now();
        while self.child.try_wait().unwrap().is_none() {
            assert!(
                t.elapsed() < Std::from_secs(secs),
                "{what}: no reset in {secs} s\n{}",
                tail(&self.log())
            );
            std::thread::sleep(Std::from_millis(10));
        }
        t.elapsed()
    }
}

impl Drop for Sim {
    /// Pull the plug.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn tail(s: &str) -> &str {
    let mut i = s.len().saturating_sub(3000);
    while !s.is_char_boundary(i) {
        i += 1;
    }
    &s[i..]
}

fn free_port() -> u16 {
    let s = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    s.local_addr().unwrap().port()
}

static CONTROLLER: StaticCell<Matter> = StaticCell::new();

#[test]
#[ignore = "needs QEMU: tools/sim/test.sh"]
fn firmware_in_the_simulator() {
    let image = std::env::var("SIM_FLASH").expect("SIM_FLASH: run tools/sim/test.sh");
    let dir = std::env::temp_dir().join(format!("thermo-sim-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let flash = dir.join("paired.bin");
    std::fs::copy(image, &flash).unwrap();

    let f = flash.clone();
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || futures_lite::future::block_on(pair_and_control(&f)).unwrap())
        .unwrap()
        .join()
        .unwrap();
    println!("ok: pair, control, power cut");

    // The rest is independent, each on its own copy of the paired flash (mode Heat, 21 °C).
    type Case = (&'static str, fn(&Path));
    let cases: [Case; 6] = [
        ("sensor faults", sensor_faults),
        ("freeze guard", freeze_guard),
        ("control stall", |f| watchdog(f, "!stall", 1, 10)),
        ("control panic", |f| watchdog(f, "!panic", 0, 10)),
        ("matter hang", |f| watchdog(f, "!hang", 100, 140)),
        ("factory reset", factory_reset),
    ];
    let jobs: Vec<_> = cases
        .into_iter()
        .map(|(name, run)| {
            let sub = dir.join(name.replace(' ', "-"));
            std::fs::create_dir_all(&sub).unwrap();
            let f = sub.join("flash.bin");
            std::fs::copy(&flash, &f).unwrap();
            (name, std::thread::spawn(move || run(&f)))
        })
        .collect();
    let mut failed = vec![];
    for (name, j) in jobs {
        let ok = j.join().is_ok();
        println!("{}: {name}", if ok { "ok" } else { "FAILED" });
        if !ok {
            failed.push(name);
        }
    }
    assert!(failed.is_empty(), "failed: {failed:?}; logs in {dir:?}");
    let _ = std::fs::remove_dir_all(dir);
}

async fn pair_and_control(flash: &Path) -> Result<(), Error> {
    let _ = env_logger::try_init_from_env(env_logger::Env::default().default_filter_or("error"));
    let matter =
        CONTROLLER
            .uninit()
            .init_with(Matter::init(&TEST_DEV_DET, TEST_DEV_COMM, &TEST_DEV_ATT, 0));
    let crypto = test_only_crypto();
    let socket =
        async_io::Async::<UdpSocket>::bind(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 0, 0, 0))?;
    let port = free_port();
    let peer = SocketAddrV6::new(Ipv4Addr::LOCALHOST.to_ipv6_mapped(), port, 0, 0);
    let net = pin!(matter.run(&crypto, &socket, &socket, NoNetwork));

    let flow = pin!(async {
        let mut sim = Sim::boot(flash, port, Sensor::Room(18.0));
        settle(&mut sim, "Running Matter transport").await;
        let fab = commission(matter, &crypto, peer).await?;
        let table = [(DEVICE_NODE_ID, peer)];
        let stub = pin!(stub_resolver(matter, &table));
        let drive = pin!(drive(matter, fab, sim, flash, port));
        match select(drive, stub).await {
            Either::First(r) => r,
            Either::Second(_) => unreachable!(),
        }
    });
    match select(net, flow).await {
        Either::First(_) => panic!("controller stack exited early"),
        Either::Second(r) => r,
    }
}

/// Let the controller run until the firmware log has `line`.
async fn settle(sim: &mut Sim, line: &str) {
    for _ in 0..400 {
        if sim.log().contains(line) {
            return;
        }
        Timer::after(Duration::from_millis(50)).await;
    }
    panic!("no '{line}' in the log\n{}", tail(&sim.log()));
}

/// Like [`Sim::wait`], without stopping the controller.
async fn until(sim: &mut Sim, what: &str, secs: u64, ok: impl Fn(&Status) -> bool) -> Status {
    for _ in 0..secs * 20 {
        let s = sim.last();
        if ok(&s) {
            return s;
        }
        Timer::after(Duration::from_millis(50)).await;
    }
    panic!(
        "waiting for {what}: last {:?}\n{}",
        sim.last(),
        tail(&sim.log())
    );
}

async fn drive(
    matter: &Matter<'_>,
    fab: NonZeroU8,
    mut sim: Sim,
    flash: &Path,
    port: u16,
) -> Result<(), Error> {
    // The display and Matter agree on the room.
    until(&mut sim, "a temperature", 10, |s| s.running == "Idle").await;
    Timer::after(Duration::from_millis(600)).await;
    let t = io!(matter, fab, |ex| ex.thermostat().local_temperature_read(EP))
        .into_option()
        .expect("LocalTemperature is null");
    assert!((1770..=1830).contains(&t), "LocalTemperature {t}");
    assert_ne!(sim.last().digits, "404040", "display shows ---");

    // Heat to 21 °C: the furnace starts, Matter says so, and a warm room stops it.
    io!(matter, fab, |ex| ex
        .thermostat()
        .occupied_heating_setpoint_write(EP, 2100));
    io!(matter, fab, |ex| ex
        .thermostat()
        .system_mode_write(EP, SystemModeEnum::Heat));
    until(&mut sim, "heat on", 15, |s| s.heat && !s.cool).await;
    Timer::after(Duration::from_millis(600)).await;
    let r = io!(matter, fab, |ex| ex
        .thermostat()
        .thermostat_running_state_read(EP));
    assert!(r.contains(RelayStateBitmap::HEAT));
    sim.sensor(Sensor::Room(23.0));
    until(&mut sim, "heat off", 10, |s| !s.heat && s.running == "Idle").await;

    // Cool to 22.5 °C, then off.
    sim.sensor(Sensor::Room(25.0));
    io!(matter, fab, |ex| ex
        .thermostat()
        .occupied_cooling_setpoint_write(EP, 2250));
    io!(matter, fab, |ex| ex
        .thermostat()
        .system_mode_write(EP, SystemModeEnum::Cool));
    until(&mut sim, "cool on", 15, |s| s.cool && !s.heat).await;
    io!(matter, fab, |ex| ex
        .thermostat()
        .system_mode_write(EP, SystemModeEnum::Off));
    until(&mut sim, "all off", 10, |s| !s.cool && !s.heat).await;

    // Pull the plug mid-heat. It must come back paired, with its settings, and respect the off time.
    sim.sensor(Sensor::Room(18.0));
    io!(matter, fab, |ex| ex
        .thermostat()
        .system_mode_write(EP, SystemModeEnum::Heat));
    until(&mut sim, "heat before the cut", 15, |s| s.heat).await;
    // Settings are saved once they have not changed for 3 s (it spares the flash).
    Timer::after(Duration::from_secs(5)).await;
    drop(sim);
    let mut sim = Sim::boot(flash, port, Sensor::Room(18.0));
    let on = until(&mut sim, "heat after the cut", 20, |s| s.heat).await;
    assert!(on.tick >= 300, "furnace restarted after {} s", on.tick);
    settle(&mut sim, "Running Matter transport").await;
    matter.with_state(|s| s.sessions.remove_case_for_peer(fab, DEVICE_NODE_ID));
    let sp = io!(matter, fab, |ex| ex
        .thermostat()
        .occupied_heating_setpoint_read(EP));
    assert_eq!(sp, 2100);
    // Leave it up long enough to end the run of quick boots.
    Timer::after(Duration::from_secs(8)).await;
    Ok(())
}

/// Boot a paired unit in a cold room and wait for the furnace.
fn heating(flash: &Path) -> Sim {
    let mut sim = Sim::boot(flash, free_port(), Sensor::Room(18.0));
    let s = sim.wait("heat", 20, |s| s.heat);
    assert!(s.tick >= 300, "min off time skipped after a boot: {s:?}");
    sim
}

fn sensor_faults(flash: &Path) {
    let mut sim = heating(flash);
    // (fault, seconds until heat must be off): stale after 120 s, stuck after 600 s.
    for (what, s, within) in [
        ("converter failure", Sensor::Dead, 140),
        ("open sensor", Sensor::Stuck(3300), 140),
        ("shorted sensor", Sensor::Stuck(0), 140),
        ("stuck reading", Sensor::Stuck(mv(18.0)), 760),
    ] {
        let from = sim.last().tick;
        sim.sensor(s);
        let f = sim.wait(what, 25, |s| s.running == "SensorFault");
        assert!(!f.heat && !f.cool, "{what}: {f:?}");
        assert!(
            f.tick - from <= within,
            "{what}: off after {}",
            f.tick - from
        );
        assert_eq!(f.digits, "404040", "{what}: display must show ---");
        sim.sensor(Sensor::Room(18.0));
        let back = sim.wait("recovery", 20, |s| s.heat);
        assert!(back.tick - f.tick >= 299, "{what}: off time skipped");
    }
}

/// Dead sensor in a cold house: bounded heat after 30 min, none if the die sensor is warm or dead too.
fn freeze_guard(flash: &Path) {
    let mut sim = heating(flash);
    sim.sensor(Sensor::Dead);
    let f = sim.wait("fault", 10, |s| s.running == "SensorFault");
    sim.send("d15");
    let g = sim.wait("freeze guard", 60, |s| s.running == "FreezeGuard");
    assert!(g.heat && g.tick - f.tick >= 1790, "{g:?}");
    let off = sim.wait("guard pause", 40, |s| !s.heat);
    assert!((850..=950).contains(&(off.tick - g.tick)), "{off:?}");
    let g = sim.wait("next guard", 80, |s| s.heat);
    sim.send("d50");
    let off = sim.wait("warm die", 5, |s| !s.heat);
    assert!(off.tick - g.tick < 100, "{off:?}");
}

/// A fault that must end in a reset between `min` and `max` real seconds, and a clean start after it.
fn watchdog(flash: &Path, cmd: &str, min: u64, max: u64) {
    let mut sim = heating(flash);
    sim.send(cmd);
    let t = sim.wait_reset(cmd, max).as_secs();
    assert!(t >= min, "{cmd}: reset after only {t} s");
    drop(sim);
    let mut sim = Sim::boot(flash, free_port(), Sensor::Room(18.0));
    let first = sim.wait("a restart", 10, |s| s.tick > 0);
    assert!(!first.heat && !first.cool, "{first:?}");
    sim.wait("heat again", 20, |s| s.heat);
}

/// Six quick power cycles unpair it, and it stops heating.
fn factory_reset(flash: &Path) {
    for i in 1..6 {
        let mut sim = Sim::boot(flash, free_port(), Sensor::Room(18.0));
        // The count is saved just before Matter starts; the run of quick boots ends after 10 s.
        let t = Instant::now();
        while !sim.log().contains("Running Matter transport") {
            assert!(t.elapsed() < Std::from_secs(8), "{}", tail(&sim.log()));
            std::thread::sleep(Std::from_millis(20));
        }
        sim.wait("a boot", 5, |s| s.tick > 0);
        assert!(!sim.log().contains("factory reset"), "reset on boot {i}");
    }
    let mut sim = Sim::boot(flash, free_port(), Sensor::Room(18.0));
    sim.wait_reset("factory reset", 15);
    assert!(sim.log().contains("factory reset"), "{}", tail(&sim.log()));
    drop(sim);
    let mut sim = Sim::boot(flash, free_port(), Sensor::Room(18.0));
    let s = sim.wait("ten minutes", 20, |s| s.tick > 600);
    assert!(!s.heat && s.running == "Idle", "still set to heat: {s:?}");
}
