# DeA Reader

A small Linux daemon that reads live data from the **De Agostini weather station** control unit over USB and logs it to CSV files.

![De Agostini weather station](https://user-images.githubusercontent.com/15829877/130367641-15b14f5a-2320-4fe8-8570-8837af5f9190.png)

## Features

- Reads the station's control unit directly over USB (no vendor software needed)
- Polls every 60 seconds and validates each sample by reading it twice and comparing the two reads
- Logs indoor and outdoor temperature and humidity, rain, wind and barometric pressure
- Writes plain CSV files that work with any spreadsheet, plotting tool or data library
- Ships with a Dockerfile and a Docker Compose file for unattended operation

## Requirements

- Linux with USB access to the station (root, or a udev rule for USB vendor `0x1130`, product `0x6880`)
- A De Agostini weather station control unit connected over USB

## Quick start with Docker (recommended)

```sh
git clone https://github.com/federicoB/DeA_reader.git
cd DeA_reader
docker compose up -d --build
```

CSV files appear in `./data`. To follow the live readings:

```sh
docker compose logs -f
```

The container needs access to `/dev/bus/usb`, so the Compose file runs it privileged. Timestamps use the container's timezone, which is UTC unless you set `TZ` to your timezone under `environment` in `docker-compose.yml`.

## Building from source

Install the dependencies (Debian or Ubuntu):

```sh
sudo apt-get install build-essential cmake radlib-dev libusb-dev libusb-1.0-0-dev
```

Build and run:

```sh
cmake .
make
sudo ./dea_reader
```

## Running the tests

The decoding is tested against the shared fixtures in `tests/fixtures/`. The tests are not built by default; enabling them downloads [cJSON](https://github.com/DaveGamble/cJSON) at configure time (the station libraries are not needed):

```sh
cmake -S . -B build -DDEA_TESTS=ON
cmake --build build
ctest --test-dir build --output-on-failure
```

## Configuration

| Environment variable | Default | Description |
|---|---|---|
| `DATA_FOLDER` | current directory | Folder where the CSV files are written. It must already exist. |

## Output

The program appends one row per sample to each file. The files have no header row. Timestamps use the format `YYYY-MM-DD HH:MM:SS` in local time.

| File | Columns |
|---|---|
| `internal_temp.csv` | timestamp, temperature (°C), humidity (%) |
| `external_temp.csv` | timestamp, temperature (°C), humidity (%) |
| `pressure.csv` | timestamp, pressure (hPa) |
| `wind.csv` | timestamp, average speed (mph), gust speed (mph), direction (degrees) |
| `rain.csv` | timestamp, cumulative rain (mm) |

The outdoor reading comes from external channel 1, with channel 3 as a fallback when channel 1 has no data. Rows are skipped while no outdoor sensor reports data, and while the rain gauge reports no data. Invalid indoor readings are written as `9999`.

## Known issues

- Rain and wind are only as good as the outdoor sensors: a disconnected anemometer reports 0, which cannot be told apart from calm air.

## Credits

Based on the original 2011 code by Folly from the MeteoNetwork forum, refactored and fixed by Federico Bertani.

## License

[GPL-3.0](LICENSE)
