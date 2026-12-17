# Per-unit onboarding label and factory data (`thermo-label`)

```
cargo run -p thermo-label -- --out out/ --count 10 --start-serial 1 [--size 40x46] [--vendor-id 0xFFF1] [--product-id 0x8001]
```

Per unit it draws a random valid passcode (1..=99999998, excluding 11111111…99999999, 12345678, 87654321)
and a 12-bit discriminator from `/dev/urandom`, and writes:

- `<serial>.svg`: label in physical mm (QR `MT:` payload, dashed 11-digit manual code, serial). Default 40×46 mm.
  **The lid interior size is not final**: pass `--size WxH` once the case lid is dimensioned.
- `<serial>.factory`: factory data for the firmware.
- `index.csv`: all units, **contains passcodes; keep private, do not commit.**

Default vendor/product IDs are the Matter test VID 0xFFF1 / PID 0x8001; change them for anything shipped.

## Factory data format `thermo-factory-v1`

UTF-8 text, one `key=value` per line, `#` comments:
`format`, `serial`, `vendor_id`, `product_id` (decimal), `discriminator` (decimal, 0..4095),
`passcode` (8 digits), `manual_code` (11 digits), `qr_payload` (`MT:…`).

The firmware flashes this into a factory partition and derives the SPAKE2+ verifier from the passcode
(precomputing salt/verifier in the tool is future work).

Tests check the connectedhomeip vectors (default payload `MT:M5L90MP500K64J00000`; manual codes for passcode 12345679 / discriminator 2560).
