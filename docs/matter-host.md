# Running the Matter host (`thermo-host`)

`thermo-host` is the whole thermostat without the hardware: a real Matter node (device type
Thermostat, 0x0301) on your LAN, driven by the simulated room from `thermo-sim` and the same
`thermo-core` control loop the firmware will run. Use it to try Home Assistant before the board exists.
Matter details: [ADR 0005](adr/0005-matter-stack.md).

## Run it

```bash
cargo run --release -p thermo-host
```

It prints the pairing codes, then logs the room once a minute:

```
Manual pairing code: 34970112332
QR payload:          MT:-24J0AFN00KA0648G00
t=0s indoor=20.00C outdoor=5.0C relays=Outputs { w1: false, y1: false, g: false }
```

(The node also prints its own QR code as ASCII art; the manual code is the same.)

Options (all optional): `--passcode N` (default 20202021), `--discriminator N` (default 3840),
`--indoor C` (20), `--outdoor C` (5), `--store DIR` (where Matter keeps its fabric data; default is
rs-matter's temp-dir store). `thermo-label` makes real per-unit codes (random passcodes, in its private `index.csv`); pass one
of those passcodes/discriminators here to rehearse a unit's label. Delete the store directory to factory-reset the node.

The host uses the Matter *test* vendor ID and test attestation certificates, so controllers show an
"uncertified device" warning. That is expected for a DIY build.

## Commission from Home Assistant

Needs the **Matter** integration (the Matter Server add-on) and the HA companion app or a browser
on the same LAN/VLAN as the machine running `thermo-host` (mDNS and IPv6 multicast must pass).

1. Settings → Devices & services → Add integration → **Matter** → "No, I have a code" (or Add device).
2. Enter the manual pairing code, or scan the QR from the host's console.
3. Accept the uncertified-device prompt. The node commissions on-network (no Bluetooth, no Wi-Fi setup).

You then get a Thermostat entity: current temperature (LocalTemperature), heat/cool/auto mode and
setpoints, and the running action (heating/cooling/idle) from RunningState. Set a mode and a
setpoint above the current temperature; the log shows the furnace relay `w1` turn on and the room warm.

Firewall: UDP 5540 (Matter) and 5353 (mDNS) must be open. If commissioning times out, check that the
HA host can resolve `_matterc._udp` records from the host machine (`avahi-browse -r _matterc._udp`).

## Tests

`cargo test -p thermo-host` runs a node and a controller in one process: it commissions over UDP,
then reads LocalTemperature, writes SystemMode and the heating setpoint, and checks that the furnace
turns on and RunningState follows, using rs-matter's own commissioner and client. The only stub is mDNS
(device and controller share one host's port 5353), as in rs-matter's own tests.
