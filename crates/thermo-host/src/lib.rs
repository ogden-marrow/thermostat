//! A full Matter Thermostat (device type 0x0301) on Linux. The room is `thermo-sim`'s model;
//! the control loop is `thermo-core`; the Matter side is `thermo-matter`.

use embassy_time_queue_utils as _; // links the timer queue rs-matter needs on std
use rs_matter::dm::clusters::app::thermostat::{self, ThermostatHandler, ThermostatHooks};
use rs_matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter::dm::devices::DEV_TYPE_THERMOSTAT;
use rs_matter::dm::{Async, AsyncHandler, ChainedHandler, DataModel, Dataver, Endpoint, Node};
use rs_matter::{clusters, devices, root_endpoint};
use thermo_core::{Config, Controller, Outputs};
use thermo_matter::ThermoHooks;
use thermo_sim::{Plant, Room};

/// The thermostat lives on endpoint 1.
pub const THERMOSTAT_EP: u16 = 1;
/// KV key the Thermostat handler persists its setpoints under.
const KV_KEY: u16 = rs_matter::persist::VENDOR_KEYS_START + 0x20;
/// The sensor reports every this many seconds, as the firmware NTC loop does.
const SENSE_EVERY_S: u64 = 10;

pub const NODE: Node<'static> = Node {
    endpoints: &[
        root_endpoint!(eth),
        Endpoint::new(
            THERMOSTAT_EP,
            devices!(DEV_TYPE_THERMOSTAT),
            clusters!(
                desc::DescHandler::CLUSTER,
                <&ThermoHooks as ThermostatHooks>::CLUSTER
            ),
        ),
    ],
};

/// The Thermostat cluster handler for [`NODE`]'s endpoint 1.
pub fn thermostat_handler(
    mut rand: impl rand::Rng,
    hooks: &ThermoHooks,
) -> ThermostatHandler<&ThermoHooks> {
    ThermostatHandler::new(Dataver::new_rand(&mut rand), THERMOSTAT_EP, KV_KEY, hooks)
}

/// `root` serves endpoint 0 (the stack's, or `EthSysHandlerBuilder` where no stack runs);
/// this adds Descriptor and Thermostat on endpoint 1.
pub fn data_model<'a, R: AsyncHandler + 'a>(
    root: R,
    mut rand: impl rand::Rng,
    handler: &'a ThermostatHandler<&'a ThermoHooks>,
) -> impl DataModel + 'a {
    (
        NODE,
        ChainedHandler::new(
            |e, c| e == THERMOSTAT_EP && c == <&ThermoHooks as ThermostatHooks>::CLUSTER.id,
            Async(thermostat::HandlerAdaptor(handler)),
            ChainedHandler::new(
                |e, c| e == THERMOSTAT_EP && c == desc::DescHandler::CLUSTER.id,
                Async(desc::DescHandler::new(Dataver::new_rand(&mut rand)).adapt()),
                root,
            ),
        ),
    )
}

/// The simulated house: a room, a controller, and the outdoor temperature.
pub struct House {
    pub plant: Plant,
    pub outdoor_c: f64,
    ctl: Controller,
    last_out: Outputs,
}

impl House {
    pub fn new(indoor_c: f64, outdoor_c: f64) -> Self {
        Self {
            plant: Plant::new(Room::default(), indoor_c),
            outdoor_c,
            ctl: Controller::new(Config::default(), 0),
            last_out: Outputs::default(),
        }
    }

    pub fn outputs(&self) -> Outputs {
        self.last_out
    }

    /// One second: sense, publish to Matter, read the user's settings back, control, heat or cool.
    pub fn tick(&mut self, hooks: &ThermoHooks, now_s: u64) {
        let sensed = self.plant.sense();
        if now_s.is_multiple_of(SENSE_EVERY_S) {
            hooks.set_local_temperature(sensed as f32, now_s);
        }
        self.last_out = self.ctl.step(&hooks.inputs(), now_s);
        hooks.set_running(self.ctl.running());
        self.plant.advance(self.last_out, self.outdoor_c);
    }
}
