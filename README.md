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

The container needs access to `/dev/bus/usb`, so the Compose file runs it privileged. Timestamps use the container's timezone, which is UTC unless you set `TZ` (for example `TZ=Europe/Rome`) under `environment` in `docker-compose.yml`.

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

The outdoor reading comes from external channel 1. Rows are skipped while the outdoor sensor is disconnected. Invalid indoor readings are written as `9999`.

## Known issues

- `rain.csv` and `wind.csv` are always written to the working directory and ignore `DATA_FOLDER`. With Docker, they end up inside the container instead of in `./data`.
- External channel 3 is not read correctly, so it cannot serve as a backup for channel 1.
- Memory use grows slowly, by about 1 MB per week. Restarting the program resets it.

## Credits

Based on the original 2011 code by Folly from the MeteoNetwork forum, refactored and fixed by Federico Bertani.

## License

[GPL-3.0](LICENSE)
