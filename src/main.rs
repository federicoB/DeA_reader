use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use dea_reader::acquire::{AcquireError, acquire};
use dea_reader::config::Config;
use dea_reader::output::Output;
use dea_reader::output::csv::CsvOutput;
use dea_reader::output::mqtt::MqttOutput;
use dea_reader::record::Record;
use dea_reader::replay::ReplayStation;
use dea_reader::station::{Station, StationError, UsbStation};
use log::{error, info, warn};

/// Read attempts per poll; the first read after idle is normally empty.
const ATTEMPTS: u32 = 5;
/// Pause between the reads of a pair, as in v1.
const USB_PAUSE: Duration = Duration::from_secs(1);

fn open_station(config: &Config) -> Result<Box<dyn Station>, StationError> {
    match &config.replay_dir {
        Some(dir) => Ok(Box::new(ReplayStation::open(dir)?)),
        None => Ok(Box::new(UsbStation::open()?)),
    }
}

fn show(v: Option<impl ToString>) -> String {
    v.map_or_else(|| "-".into(), |v| v.to_string())
}

fn log_sample(r: &Record) {
    info!(
        "sample: indoor {}°C {}%, outdoor 1 {}°C {}%, pressure {} hPa, rain {} mm, wind {} km/h gust {} km/h dir {}°",
        show(r.indoor_temp_c),
        show(r.indoor_humidity_pct),
        show(r.ch1_temp_c),
        show(r.ch1_humidity_pct),
        r.pressure_hpa,
        show(r.rain_total_mm),
        r.wind_avg_kmh,
        r.wind_gust_kmh,
        r.wind_dir_deg,
    );
}

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            error!("configuration: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut outputs: Vec<Box<dyn Output>> = Vec::new();
    if config.csv {
        outputs.push(Box::new(CsvOutput::new(&config.data_folder)));
    }
    if let Some(mqtt) = &config.mqtt {
        outputs.push(Box::new(MqttOutput::start(mqtt)));
    }
    let pause = if config.replay_dir.is_some() {
        Duration::ZERO
    } else {
        USB_PAUSE
    };
    info!(
        "dea_reader {} starting: outputs {}, polling every {}s{}",
        env!("CARGO_PKG_VERSION"),
        outputs
            .iter()
            .map(|o| o.name())
            .collect::<Vec<_>>()
            .join(","),
        config.poll_interval.as_secs(),
        if config.replay_dir.is_some() {
            ", replay mode"
        } else {
            ""
        },
    );

    let mut station: Option<Box<dyn Station>> = None;
    loop {
        let started = Instant::now();

        if station.is_none() {
            station = open_station(&config)
                .map_err(|e| warn!("{e}; retrying in {}s", config.poll_interval.as_secs()))
                .ok();
        }
        if let Some(s) = station.as_mut() {
            match acquire(s.as_mut(), ATTEMPTS, pause) {
                Ok(readings) => {
                    let record = Record::new(SystemTime::now(), &readings);
                    log_sample(&record);
                    for output in &mut outputs {
                        if let Err(e) = output.write(&record) {
                            warn!("{}: {e}", output.name());
                        }
                    }
                }
                Err(AcquireError::Station(e)) => {
                    warn!("{e}; reopening the station");
                    station = None;
                }
                Err(e) => warn!("{e}"),
            }
        }

        sleep(config.poll_interval.saturating_sub(started.elapsed()));
    }
}
