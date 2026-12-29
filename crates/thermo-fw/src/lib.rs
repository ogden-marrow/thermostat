//! Thermostat firmware logic. Everything here is hardware-independent and host-tested; `main.rs`
//! (feature `esp`) binds it to the ESP32-C6 pins.
#![no_std]

#[cfg(test)]
extern crate std;

pub mod control;
pub mod display;
pub mod factory;
pub mod ntc;
pub mod status;
