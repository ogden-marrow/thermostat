# Per-unit onboarding label and factory data (`thermo-label`)

```
cargo run -p thermo-label -- --out out/ --count 10 --start-serial 1 [--size 60x50] [--vendor-id 0xFFF1] [--product-id 0x8001]
```

Per unit it draws a random valid passcode (1..=99999998, excluding 11111111…99999999, 12345678, 87654321)
and a 12-bit discriminator from `/dev/urandom`, and writes:

- `<serial>.svg`: label in physical mm (QR `MT:` payload, dashed 11-digit manual code, serial). Default 60×50 mm.
  Sized to the lid interior in `enclosure/case.scad` (depth 30, wall 2: 116×88 mm inside). The LED light pipe (0,+30) and reset pinhole (0,−30) leave a ±28.5 mm strip in y, so 60×50 centred keeps 3.5 mm clear of both. Override with `--size WxH`.
- `<serial>.factory`: factory data for the firmware.
- `index.csv`: all units, **contains passcodes; keep private, do not commit.**

Default vendor/product IDs are the Matter test VID 0xFFF1 / PID 0x8001; change them for anything shipped.

## Factory data format `thermo-factory-v1`

UTF-8 text, one `key=value` per line, `#` comments:
`format`, `serial`, `vendor_id`, `product_id` (decimal), `discriminator` (decimal, 0..4095),
`passcode` (8 digits), `manual_code` (11 digits), `qr_payload` (`MT:…`), `spake2p_salt` (hex, 32 random bytes), `spake2p_iterations` (1000), `spake2p_w0` (hex, 32 B), `spake2p_l` (hex, 65 B uncompressed P-256 point).

The firmware flashes this into a factory partition. The SPAKE2+ verifier (W0, L) is precomputed per spec: PBKDF2-HMAC-SHA256 over the passcode (4 bytes LE) gives 80 bytes; w0 and w1 are the two 40-byte halves mod n; W0 = w0, L = w1·P. The Matter verifier blob is `w0 ‖ L` (97 bytes). The passcode itself stays in the file for now (needed for the label/index only; the device does not need it once the verifier is flashed).

Tests check the connectedhomeip vectors (spake2p tool defaults: passcode 20202021, salt `SPAKE2P Key Salt`, 1000 iterations; default payload `MT:M5L90MP500K64J00000`; manual codes for passcode 12345679 / discriminator 2560).
