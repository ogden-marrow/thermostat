//! Small device-health rules: status LED, factory reset by power cycling, and the network liveness check.

use thermo_core::Running;

/// Status LED at `ms` since boot. Fast blink: no room temperature. Slow blink: not paired yet.
/// Off: all is well (the display already shows the temperature).
pub fn led(running: Running, paired: bool, ms: u64) -> bool {
    match running {
        Running::SensorFault | Running::FreezeGuard => ms % 250 < 125,
        _ if !paired => ms % 2000 < 100,
        _ => false,
    }
}

/// The board has no user button, so this many quick power cycles (or RESET presses) in a row unpair it.
pub const RESET_BOOTS: u8 = 6;
/// Staying up this long ends the run of quick boots.
pub const QUICK_BOOT_S: u64 = 10;

/// Given the stored count of quick boots, the count to store now and whether to factory reset.
pub fn on_boot(stored: Option<u8>) -> (u8, bool) {
    let n = stored.unwrap_or(0).saturating_add(1);
    if n >= RESET_BOOTS {
        (0, true)
    } else {
        (n, false)
    }
}

/// The Matter side must check in at least this often. If it hangs, the control loop stops feeding the
/// watchdog and the chip restarts. Long enough for pairing's slow crypto and flash writes.
pub const MATTER_TIMEOUT_S: u64 = 120;

pub fn matter_alive(now_s: u64, last_beat_s: u64) -> bool {
    now_s.saturating_sub(last_beat_s) <= MATTER_TIMEOUT_S
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn led_patterns() {
        let on = |r, p, span| (0..span).filter(|&ms| led(r, p, ms)).count();
        assert_eq!(on(Running::Idle, true, 4000), 0);
        assert_eq!(on(Running::Heating, false, 4000), 200);
        assert_eq!(on(Running::SensorFault, true, 1000), 500);
        assert_eq!(on(Running::FreezeGuard, true, 1000), 500);
    }

    #[test]
    fn six_quick_boots_reset_once() {
        let mut stored = None;
        for _ in 1..RESET_BOOTS {
            let (n, reset) = on_boot(stored);
            assert!(!reset);
            stored = Some(n);
        }
        assert_eq!(on_boot(stored), (0, true));
        assert_eq!(on_boot(Some(0)), (1, false));
        assert!(on_boot(Some(255)).1);
    }

    #[test]
    fn matter_liveness() {
        assert!(matter_alive(120, 0));
        assert!(!matter_alive(121, 0));
        assert!(matter_alive(5, 9));
    }
}
