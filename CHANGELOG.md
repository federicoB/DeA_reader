# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.0.2] - 2026-12-03

### Added
- Home Assistant "Last reading" sensor (timestamp of the latest sample). It changes with every sample, so it shows whether the station is still reporting even when all the values stay the same; use it for "no data" alerts.

## [2.0.1] - 2026-12-02

### Added
- Prebuilt Docker images on GitHub Container Registry: `ghcr.io/federicob/dea_reader`, tagged with the version (for example `:2.0.1`) and `:latest`. `docker-compose.yml` uses it, so `--build` is no longer needed.
- Continuous integration on GitHub Actions: tests run on every push and pull request.

## [2.0.0] - 2026-12-02

Version 2 is a rewrite in Rust. The output format and the Docker setup change; see "Upgrading from 1.x" in the README.

### Added
- MQTT output with Home Assistant discovery, availability and a last will (`OUTPUT=mqtt` or `csv,mqtt`). Discovery is sent again when Home Assistant restarts.
- Replay mode (`REPLAY_DIR`) to run without the station.
- Configuration for the poll interval and MQTT through environment variables.
- The station is reopened automatically after a USB error.

### Changed
- Rewritten in Rust. The Docker image is a single static binary of under 2 MB (previously about 400 MB).
- The five CSV files are replaced by a single `readings.csv` with a header row, UTC timestamps, metric units (wind in km/h) and empty cells for missing values.
- All three outdoor channels are reported separately; the channel 3 fallback for channel 1 is gone.
- The container no longer runs privileged and writes to `/data`.

### Removed
- The C implementation and its radlib and libusb 0.1 dependencies.

## [1.0.1] - 2026-12-01

### Fixed
- `rain.csv` and `wind.csv` are now written to `DATA_FOLDER` like the other files. Previously they were lost when the Docker container was recreated.
- External channel 3 is decoded correctly, so it works as a fallback for channel 1.
- A malformed USB packet can no longer cause an out-of-bounds read or write.
- Fixed a memory leak of about 1 MB per week.
- Log output is no longer delayed in `docker logs`.
- No more `rain.csv` rows with a bogus value while the rain gauge reports no data.
- The program exits with an error when the station cannot be found or opened, instead of crashing.
- The pressure log line shows hPa instead of the wrong "inHg" label.

### Added
- Decoding tests based on shared fixtures (`cmake -DDEA_TESTS=ON`).

## [1.0.0] - 2026-11-30

First tagged release. It covers the C implementation as it has run in production since 2021.

### Added
- USB reader for the De Agostini weather station control unit, based on the original 2011 MeteoNetwork code.
- CSV logging of indoor and outdoor temperature and humidity, rain, wind and pressure.
- Each sample is read twice and kept only if the two reads match.
- Channel 3 as a fallback for the outdoor sensor on channel 1.
- `DATA_FOLDER` environment variable for the output folder.
- Dockerfile and Docker Compose setup.

### Changed
- The polling interval is now 60 seconds.
- Timestamps use the `YYYY-MM-DD HH:MM:SS` format, which pandas parses by default.

### Fixed
- Removed the trailing comma from CSV rows.
- The Docker image now includes `tzdata` and builds without interactive prompts.

[Unreleased]: https://github.com/federicoB/DeA_reader/compare/v2.0.2...HEAD
[2.0.2]: https://github.com/federicoB/DeA_reader/compare/v2.0.1...v2.0.2
[2.0.1]: https://github.com/federicoB/DeA_reader/compare/v2.0.0...v2.0.1
[2.0.0]: https://github.com/federicoB/DeA_reader/compare/v1.0.1...v2.0.0
[1.0.1]: https://github.com/federicoB/DeA_reader/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/federicoB/DeA_reader/releases/tag/v1.0.0
