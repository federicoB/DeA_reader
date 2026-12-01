# Decoding fixtures

Language-agnostic test cases for decoding the station's USB data. Every implementation of DeA Reader runs all of them.

Each case is a pair of files with the same name.

## `<case>.packets`

One station read: the 8-byte interrupt packets in the order they arrived, one per line, as space-separated hex.

```
# comment lines start with '#': source (real capture or synthetic) and purpose
01 62 00 00 00 00 00 00
07 00 03 63 f0 fc 00 0c
```

In each packet, byte 0 is the number of valid payload bytes (0 to 7) and bytes 1 to n are the payload. The payloads joined together form the 64-byte frame. A frame may receive more than 64 bytes (the start of the next frame), and the extra bytes are ignored.

## `<case>.json`

The expected result of assembling and decoding that read.

A valid read:

```json
{
  "valid": true,
  "indoor": {"temperature_c": 4.8, "humidity_pct": 62},
  "channels": [{"temperature_c": -4.9, "humidity_pct": 63}, null, null],
  "pressure_hpa": 1010,
  "rain_total_mm": null,
  "wind": {"avg_ms": 0.0, "gust_ms": 0.0, "direction_deg": 0.0}
}
```

A rejected read:

```json
{"valid": false, "reason": "too_short"}
```

The possible reasons are `too_short` (fewer than 64 payload bytes) and `bad_length` (a packet's byte 0 is above 7).

## Rules

- `channels` lists outdoor channels 1, 2 and 3. A channel is `null` when the station reports no valid temperature and no valid humidity for it.
- A missing value is `null`, never a sentinel such as 9999.
- Floats are compared with a tolerance of 0.05.
- Expected values are the **correct** ones. An implementation that gets a case wrong must list it as a known failure, not change the fixture.
- Names starting with `real_` come from real USB captures. Names starting with `synth_` are built by hand from `real_normal`; the station's rain gauge and anemometer were not working when the captures were made, so rain and wind are covered only by synthetic cases.
