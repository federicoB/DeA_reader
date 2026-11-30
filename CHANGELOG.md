# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

[Unreleased]: https://github.com/federicoB/DeA_reader/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/federicoB/DeA_reader/releases/tag/v1.0.0
