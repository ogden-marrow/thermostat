//! What the emulator lacks, for the `sim` image only: the analog inputs (values and faults arrive as
//! text lines on UART1, one status line goes back per control tick) and a driver for QEMU's OpenCores
//! Ethernet MAC, which stands in for the radio. Everything else is the firmware that ships.
//!
//! Lines in: `m<mV>` divider voltage, `x` converter fails, `d<°C>` die temperature, `dx` die sensor gone,
//! `!stall` control loop stops, `!panic` control loop panics, `!hang` Matter side stops.

use core::cell::UnsafeCell;
use core::fmt::Write as _;
use core::sync::atomic::{AtomicBool, Ordering};
use core::task::Context;

use critical_section::Mutex;
use embassy_net_driver::{Capabilities, Driver, HardwareAddress, LinkState, RxToken, TxToken};
use esp_hal::Blocking;
use esp_hal::peripherals::{GPIO16, GPIO17, UART1};
use esp_hal::uart::{Config, Uart, UartTx};
use thermo_core::{Outputs, Running};
use thermo_fw::ntc::AdcMv;

static TX: Mutex<core::cell::RefCell<Option<UartTx<'static, Blocking>>>> =
    Mutex::new(core::cell::RefCell::new(None));
static HANG: AtomicBool = AtomicBool::new(false);

pub struct SimAdc {
    rx: esp_hal::uart::UartRx<'static, Blocking>,
    line: [u8; 16],
    len: usize,
    mv: Option<u16>,
    die: Option<f32>,
}

impl SimAdc {
    pub fn new(uart: UART1<'static>, tx: GPIO16<'static>, rx: GPIO17<'static>) -> Self {
        let (rx, tx) = Uart::new(uart, Config::default())
            .unwrap()
            .with_tx(tx)
            .with_rx(rx)
            .split();
        critical_section::with(|cs| *TX.borrow_ref_mut(cs) = Some(tx));
        Self {
            rx,
            line: [0; 16],
            len: 0,
            mv: None,
            die: None,
        }
    }

    fn poll(&mut self) {
        let mut b = [0u8; 1];
        while matches!(self.rx.read_buffered(&mut b), Ok(1)) {
            if b[0] != b'\n' {
                if self.len < self.line.len() {
                    self.line[self.len] = b[0];
                    self.len += 1;
                }
                continue;
            }
            let len = core::mem::take(&mut self.len);
            let Ok(s) = core::str::from_utf8(&self.line[..len]) else {
                continue;
            };
            match s {
                "x" => self.mv = None,
                "dx" => self.die = None,
                "!stall" => loop {
                    core::hint::spin_loop();
                },
                "!panic" => panic!("injected panic"),
                "!hang" => HANG.store(true, Ordering::Relaxed),
                _ => {
                    if let Some(v) = s.strip_prefix('m') {
                        self.mv = v.parse().ok();
                    } else if let Some(v) = s.strip_prefix('d') {
                        self.die = v.parse().ok();
                    }
                }
            }
        }
    }
}

impl AdcMv for SimAdc {
    fn read_mv(&mut self) -> Option<u16> {
        self.poll();
        self.mv
    }
    fn die_c(&mut self) -> Option<f32> {
        self.die
    }
}

/// The segments are on IO0-IO7, low-power pads: the driver waits for their clock (LP_PERI), which QEMU does
/// not have, so claiming them would hang here (not on the chip). The frame is checked from [`report`] instead.
pub struct DisplayPins;
impl DisplayPins {
    pub fn drive(&mut self, _: thermo_fw::display::Drive) {}
}

struct Line([u8; 64], usize);
impl core::fmt::Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.1 + s.len();
        self.0
            .get_mut(self.1..end)
            .ok_or(core::fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.1 = end;
        Ok(())
    }
}

/// `S <tick> <w1><y1><g> <running> <segments of digits 1..3, hex>`
pub fn report(now_s: u64, o: Outputs, r: Running, frame: [u8; 3]) {
    let mut l = Line([0; 64], 0);
    let _ = writeln!(
        l,
        "S {now_s} {}{}{} {r:?} {:02x}{:02x}{:02x}",
        o.w1 as u8, o.y1 as u8, o.g as u8, frame[0], frame[1], frame[2]
    );
    critical_section::with(|cs| {
        if let Some(tx) = TX.borrow_ref_mut(cs).as_mut() {
            let mut rest = &l.0[..l.1];
            while let Ok(n) = tx.write(rest) {
                rest = &rest[n..];
                if rest.is_empty() {
                    break;
                }
            }
        }
    });
}

/// Fault injection: the Matter executor stops making progress.
pub fn maybe_hang() {
    if HANG.load(Ordering::Relaxed) {
        loop {
            core::hint::spin_loop();
        }
    }
}

// ---- OpenCores Ethernet MAC (QEMU `open_eth`), polled ----

const BASE: usize = 0x600C_D000;
const MODER: usize = 0x00;
const MAC0: usize = 0x40;
const MAC1: usize = 0x44;
const DESC: usize = 0x400;
/// The MAC splits its 128 descriptors here: transmit below, receive from here on.
const RX0: usize = 0x40;
const RX_N: usize = 8;
const FRAME: usize = 1536;
const READY: u32 = 1 << 15; // TX: ready to send. RX: empty.
const WRAP: u32 = 1 << 13;
const PAD_CRC: u32 = 3 << 11;

#[repr(C, align(4))]
struct Bufs(UnsafeCell<[[u8; FRAME]; RX_N + 1]>);
// SAFETY: only `OpenEth`, created once, touches the buffers.
unsafe impl Sync for Bufs {}
static BUFS: Bufs = Bufs(UnsafeCell::new([[0; FRAME]; RX_N + 1]));

fn rd(off: usize) -> u32 {
    // SAFETY: a register of the emulated MAC.
    unsafe { ((BASE + off) as *const u32).read_volatile() }
}
fn wr(off: usize, v: u32) {
    // SAFETY: as above.
    unsafe { ((BASE + off) as *mut u32).write_volatile(v) }
}
fn buf(i: usize) -> *mut u8 {
    // SAFETY: `i` is at most RX_N.
    unsafe { (BUFS.0.get() as *mut u8).add(i * FRAME) }
}

pub struct OpenEth {
    next: usize,
}

impl OpenEth {
    pub fn new() -> Self {
        for i in 0..RX_N {
            let d = DESC + (RX0 + i) * 8;
            wr(d + 4, buf(i) as u32);
            wr(d, READY | if i == RX_N - 1 { WRAP } else { 0 });
        }
        // pad, full duplex, promiscuous, transmit and receive on
        wr(MODER, 0x8000 | 0x400 | 0x20 | 0x3);
        Self { next: 0 }
    }
}

pub struct Rx<'a>(&'a mut OpenEth);
pub struct Tx;

impl RxToken for Rx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, f: F) -> R {
        let i = self.0.next;
        let d = DESC + (RX0 + i) * 8;
        let len = ((rd(d) >> 16) as usize).saturating_sub(4).min(FRAME);
        // SAFETY: the MAC gave this buffer up when it cleared the EMPTY bit.
        let r = f(unsafe { core::slice::from_raw_parts_mut(buf(i), len) });
        wr(d, READY | if i == RX_N - 1 { WRAP } else { 0 });
        self.0.next = (i + 1) % RX_N;
        r
    }
}

impl TxToken for Tx {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        // SAFETY: QEMU sends synchronously, so the one transmit buffer is always free here.
        let r = f(unsafe { core::slice::from_raw_parts_mut(buf(RX_N), len.min(FRAME)) });
        wr(DESC + 4, buf(RX_N) as u32);
        wr(DESC, ((len as u32) << 16) | READY | WRAP | PAD_CRC);
        r
    }
}

impl Driver for OpenEth {
    type RxToken<'a> = Rx<'a>;
    type TxToken<'a> = Tx;

    fn receive(&mut self, cx: &mut Context) -> Option<(Rx<'_>, Tx)> {
        if rd(DESC + (RX0 + self.next) * 8) & READY != 0 {
            // Nothing yet. Poll again soon instead of wiring the interrupt.
            let at = embassy_time::Instant::now() + embassy_time::Duration::from_millis(2);
            embassy_time_schedule(at, cx);
            return None;
        }
        Some((Rx(self), Tx))
    }
    fn transmit(&mut self, _cx: &mut Context) -> Option<Tx> {
        Some(Tx)
    }
    fn link_state(&mut self, _cx: &mut Context) -> LinkState {
        LinkState::Up
    }
    fn capabilities(&self) -> Capabilities {
        let mut c = Capabilities::default();
        c.max_transmission_unit = 1514;
        c
    }
    fn hardware_address(&self) -> HardwareAddress {
        let (a, b) = (rd(MAC0).to_be_bytes(), rd(MAC1).to_be_bytes());
        HardwareAddress::Ethernet([b[2], b[3], a[0], a[1], a[2], a[3]])
    }
}

fn embassy_time_schedule(at: embassy_time::Instant, cx: &mut Context) {
    let mut t = core::pin::pin!(embassy_time::Timer::at(at));
    // Polling once queues the waker with the time driver.
    let _ = core::future::Future::poll(t.as_mut(), cx);
}
