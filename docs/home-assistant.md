# Home Assistant readiness for Matter (#12)

Researched from public docs only (no logins, 2026-12-17). Items marked **[OWNER]** can only be verified on the owner's HA.
Sources: [HA Matter integration](https://www.home-assistant.io/integrations/matter/), [matter.js server OS requirements](https://raw.githubusercontent.com/matter-js/matterjs-server/main/docs/os_requirements.md), HA community threads on IPv6/BLE.

## What HA needs
- **Matter integration + Matter Server.** HA's Matter integration talks over WebSocket to a Matter controller, the *Matter Server* app/add-on (HA OS / Supervised). On Container/Core installs you run the server yourself. Not supported on 32-bit platforms.
- **Thread vs Wi-Fi.** Our device is **Matter over Wi-Fi** (ESP32-C6 Wi-Fi 6 + BLE). No Thread border router, Thread dongle or Thread credentials are needed; ignore Thread troubleshooting threads. (The C6 has a Thread radio, but ADR 0001 chose Wi-Fi.)
- **IPv6.** Matter discovery uses mDNS and IPv6 link-local multicast even over Wi-Fi. HA host and the thermostat must be on the **same L2 segment/VLAN**, with IPv6 enabled on the HA host and its Docker network (common failure: HA in Docker/VM/Proxmox without IPv6, or mDNS blocked by AP "multicast filtering"/client isolation). The router does not need to hand out global IPv6, link-local is enough.
- **Commissioning (BLE).** A first-time pairing is done over BLE by the phone with the HA Companion app (Android needs Google Play services; iOS supported). Phone must be on the same Wi-Fi (2.4 GHz; ESP32-C6 is 2.4 GHz only) and near the thermostat. Alternative: a Bluetooth adapter on the HA host passed to the Matter Server (reported to need exclusive access, and a configured adapter on Matter Server >= 6.3); phone is the simpler path.
- **Our stack.** The device is Matter Thermostat (0x0301) with Fan Control and Humidity; HA creates a `climate`, `fan`/select and `sensor` entities. Recent HA versions are needed for the thermostat features; record the HA version below.

## Owner checklist
- [ ] **[OWNER]** Record HA version and install type (HA OS / Supervised / Container / Core / VM): ______
- [ ] **[OWNER]** Matter integration is installed (Settings > Devices & services shows Matter) and the Matter Server app is running (version: ______)
- [ ] **[OWNER]** Matter Server logs show no IPv6/mDNS errors on start
- [ ] **[OWNER]** HA host has IPv6 link-local on the LAN interface (HA OS: Settings > System > Network; Docker: IPv6 enabled)
- [ ] **[OWNER]** Router/AP: IPv6 on, multicast/mDNS not filtered, no client isolation; HA and the 2.4 GHz SSID on the same VLAN
- [ ] **[OWNER]** Phone with HA Companion app (current version) logged in to HA; Bluetooth + location permission on
- [ ] **[OWNER]** Phone is on the same Wi-Fi as the HA server during commissioning
- [ ] **[OWNER]** Optional: test the whole path with any existing Matter-over-Wi-Fi device or the `thermo-host` simulator (M2) before hardware
- [ ] Repo-side (no owner action): `thermo-label` generates pairing codes; `thermo-host` (M2) lets HA commission a simulated device
