//! Configuration from environment variables.

use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct MqttConfig {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub password: Option<String>,
    pub topic_prefix: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub csv: bool,
    pub mqtt: Option<MqttConfig>,
    pub data_folder: PathBuf,
    pub poll_interval: Duration,
    pub replay_dir: Option<PathBuf>,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ConfigError {
    #[error("OUTPUT: unknown output {0:?} (use csv, mqtt or csv,mqtt)")]
    UnknownOutput(String),
    #[error("OUTPUT is empty: enable at least one of csv, mqtt")]
    NoOutput,
    #[error("MQTT output needs MQTT_HOST")]
    MissingMqttHost,
    #[error("{0}: not a valid number: {1:?}")]
    BadNumber(&'static str, String),
}

impl Config {
    pub fn from_env() -> Result<Config, ConfigError> {
        Config::from_lookup(|key| std::env::var(key).ok().filter(|v| !v.is_empty()))
    }

    /// Builds the configuration from any key lookup (testable without touching the environment).
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let output = get("OUTPUT").unwrap_or_else(|| "csv".into());
        let (mut csv, mut mqtt) = (false, false);
        for item in output.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            match item {
                "csv" => csv = true,
                "mqtt" => mqtt = true,
                other => return Err(ConfigError::UnknownOutput(other.into())),
            }
        }
        if !csv && !mqtt {
            return Err(ConfigError::NoOutput);
        }

        let number = |key: &'static str, default: u64| -> Result<u64, ConfigError> {
            get(key).map_or(Ok(default), |v| {
                v.parse().map_err(|_| ConfigError::BadNumber(key, v))
            })
        };

        let mqtt = if mqtt {
            let port = number("MQTT_PORT", 1883)?;
            Some(MqttConfig {
                host: get("MQTT_HOST").ok_or(ConfigError::MissingMqttHost)?,
                port: u16::try_from(port)
                    .map_err(|_| ConfigError::BadNumber("MQTT_PORT", port.to_string()))?,
                user: get("MQTT_USER"),
                password: get("MQTT_PASSWORD"),
                topic_prefix: get("MQTT_TOPIC_PREFIX").unwrap_or_else(|| "dea_reader".into()),
            })
        } else {
            None
        };

        Ok(Config {
            csv,
            mqtt,
            data_folder: get("DATA_FOLDER").map_or_else(|| PathBuf::from("."), PathBuf::from),
            poll_interval: Duration::from_secs(number("POLL_INTERVAL", 60)?.max(1)),
            replay_dir: get("REPLAY_DIR").map(PathBuf::from),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn config(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let env: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| env.get(k).cloned())
    }

    #[test]
    fn defaults() {
        let c = config(&[]).expect("valid");
        assert!(c.csv);
        assert_eq!(c.mqtt, None);
        assert_eq!(c.data_folder, PathBuf::from("."));
        assert_eq!(c.poll_interval, Duration::from_secs(60));
        assert_eq!(c.replay_dir, None);
    }

    #[test]
    fn csv_and_mqtt() {
        let c = config(&[
            ("OUTPUT", "csv, mqtt"),
            ("MQTT_HOST", "broker"),
            ("MQTT_USER", "u"),
        ])
        .expect("valid");
        assert!(c.csv);
        let m = c.mqtt.expect("mqtt enabled");
        assert_eq!(
            (m.host.as_str(), m.port, m.topic_prefix.as_str()),
            ("broker", 1883, "dea_reader")
        );
        assert_eq!(m.user.as_deref(), Some("u"));
    }

    #[test]
    fn mqtt_needs_host() {
        assert_eq!(
            config(&[("OUTPUT", "mqtt")]),
            Err(ConfigError::MissingMqttHost)
        );
    }

    #[test]
    fn rejects_unknown_output_and_bad_numbers() {
        assert_eq!(
            config(&[("OUTPUT", "csv,kafka")]),
            Err(ConfigError::UnknownOutput("kafka".into()))
        );
        assert_eq!(config(&[("OUTPUT", ",")]), Err(ConfigError::NoOutput));
        assert_eq!(
            config(&[("POLL_INTERVAL", "1m")]),
            Err(ConfigError::BadNumber("POLL_INTERVAL", "1m".into()))
        );
        assert_eq!(
            config(&[
                ("OUTPUT", "mqtt"),
                ("MQTT_HOST", "b"),
                ("MQTT_PORT", "70000")
            ]),
            Err(ConfigError::BadNumber("MQTT_PORT", "70000".into()))
        );
    }
}
