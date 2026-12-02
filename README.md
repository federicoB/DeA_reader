# DeA Reader

A small Linux daemon that reads live data from the **De Agostini weather station** control unit over USB and publishes it to **CSV** and/or **MQTT** (with Home Assistant auto-discovery).

![De Agostini weather station](https://user-images.githubusercontent.com/15829877/130367641-15b14f5a-2320-4fe8-8570-8837af5f9190.png)

## Features

- Reads the station's control unit directly over USB (no vendor software needed)
- Polls every 60 seconds and keeps a sample only when two consecutive reads agree
- Indoor and up to three outdoor temperature/humidity sensors, pressure, rain and wind
- **CSV output**: one file with a header row, metric units, UTC timestamps
- **MQTT output**: the station appears in Home Assistant as a device, with no YAML
- Written in Rust: a single static binary in a Docker image of under 2 MB
- Replay mode to run everything without the station

## Requirements

- Linux with the station's control unit connected over USB (USB ID `1130:6880`)
- Docker, or a Rust toolchain to build from source

## Quick start with Docker (recommended)

```sh
git clone https://github.com/federicoB/DeA_reader.git
cd DeA_reader
docker compose up -d
docker compose logs -f
```

This pulls the prebuilt image `ghcr.io/federicob/dea_reader:latest`. Version tags are published too (for example `:2.0.1`); set one in `docker-compose.yml` to pin a release. To build the image yourself instead, run `docker compose up -d --build`.

Samples are written to `./data/readings.csv`. To publish to MQTT as well, set `OUTPUT=csv,mqtt` and `MQTT_HOST` in `docker-compose.yml`.

The container gets access to USB devices through a device rule instead of privileged mode, so it keeps working if the station is unplugged and plugged back in.

## Configuration

All settings are environment variables.

| Variable | Default | Description |
|---|---|---|
| `OUTPUT` | `csv` | `csv`, `mqtt` or `csv,mqtt` |
| `DATA_FOLDER` | `.` (`/data` in Docker) | Folder for `readings.csv`. It must exist. |
| `POLL_INTERVAL` | `60` | Seconds between samples |
| `MQTT_HOST` | — | Broker host name, required for MQTT |
| `MQTT_PORT` | `1883` | Broker port |
| `MQTT_USER`, `MQTT_PASSWORD` | — | Broker credentials, if needed |
| `MQTT_TOPIC_PREFIX` | `dea_reader` | Prefix for the state and availability topics, also used as the device ID |
| `REPLAY_DIR` | — | Read `.packets` files from this folder instead of the USB station |
| `RUST_LOG` | `info` | Log level (`debug` shows every USB read) |

## CSV output

`readings.csv` gets one row per sample. A missing value (for example a disconnected sensor) is an empty cell.

| Column | Unit |
|---|---|
| `time` | UTC, RFC 3339 (`2026-12-01T21:35:05Z`) |
| `indoor_temp_c`, `indoor_humidity_pct` | °C, % |
| `ch1_temp_c` … `ch3_humidity_pct` | °C, %, outdoor channels 1 to 3 |
| `pressure_hpa` | hPa |
| `rain_total_mm` | mm, running total reported by the station |
| `wind_avg_kmh`, `wind_gust_kmh` | km/h |
| `wind_dir_deg` | degrees |

## Home Assistant (MQTT)

With MQTT enabled, the reader publishes:

- **Discovery** messages (retained) under `homeassistant/sensor/<prefix>/…/config`. Home Assistant creates a "DeA Weather Station" device with one sensor per value. Outdoor channels appear once they first report data.
- **State**: one retained JSON message per sample on `<prefix>/state`, with the same field names as the CSV columns.
- **Availability** on `<prefix>/availability`: `online` while running, `offline` (last will) when the reader stops or loses the connection.

The MQTT integration must be set up in Home Assistant with discovery enabled (the default). If the broker is unreachable, the reader keeps writing CSV and reconnects in the background.

## Building from source

```sh
cargo build --release
sudo ./target/release/dea_reader
```

USB access needs root, or a udev rule that gives your user access to the device `1130:6880`.

## Tests

```sh
cargo test
```

The decoding is checked against shared fixtures in `tests/fixtures/`: raw USB reads with their expected readings, some captured from a real station and some built by hand (see `tests/fixtures/README.md`).

To try the whole program without a station:

```sh
REPLAY_DIR=tests/fixtures POLL_INTERVAL=1 cargo run
```

## Upgrading from 1.x

Version 2 is a rewrite with a new output format:

- The five CSV files of 1.x are replaced by a single `readings.csv`. Existing files are left untouched.
- Timestamps are in UTC (previously local time), so `TZ` is no longer needed.
- Wind is in km/h instead of mph.
- In Docker, data goes to `/data` in the container (previously `/app/data`), and the container no longer runs privileged. Use the new `docker-compose.yml`.

## Credits

Based on the original 2011 C code by Folly from the MeteoNetwork forum, refactored and fixed by Federico Bertani, and rewritten in Rust for version 2.

## License

[GPL-3.0](LICENSE)
