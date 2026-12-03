//! MQTT output for Home Assistant: discovery, availability and one JSON
//! state message per sample. Publishing never blocks the poll loop.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use log::{info, warn};
use rumqttc::{Client, Event, LastWill, MqttOptions, Packet, QoS};
use serde_json::{Value, json};

use super::{Output, OutputError};
use crate::config::MqttConfig;
use crate::record::Record;

/// Requests queued while the broker is unreachable; beyond this, samples are dropped.
const QUEUE: usize = 32;
const RECONNECT_DELAY: Duration = Duration::from_secs(5);
/// Home Assistant's birth/will topic: discovery is re-sent when it comes back online.
const HA_STATUS: &str = "homeassistant/status";

/// One Home Assistant sensor, mapped to a `Record` field.
struct Sensor {
    field: &'static str,
    name: &'static str,
    device_class: Option<&'static str>,
    /// `None` for values without a unit (the timestamp).
    unit: Option<&'static str>,
    /// `None` for wind direction: averaging angles is meaningless.
    state_class: Option<&'static str>,
    /// Outdoor channel (0-based) this sensor belongs to; announced only once it reports data.
    channel: Option<usize>,
}

const fn sensor(
    field: &'static str,
    name: &'static str,
    device_class: Option<&'static str>,
    unit: Option<&'static str>,
    state_class: Option<&'static str>,
    channel: Option<usize>,
) -> Sensor {
    Sensor {
        field,
        name,
        device_class,
        unit,
        state_class,
        channel,
    }
}

const TEMP: Option<&str> = Some("temperature");
const HUM: Option<&str> = Some("humidity");
const M: Option<&str> = Some("measurement");

const SENSORS: [Sensor; 14] = [
    sensor(
        "indoor_temp_c",
        "Indoor temperature",
        TEMP,
        Some("°C"),
        M,
        None,
    ),
    sensor(
        "indoor_humidity_pct",
        "Indoor humidity",
        HUM,
        Some("%"),
        M,
        None,
    ),
    sensor(
        "ch1_temp_c",
        "Outdoor 1 temperature",
        TEMP,
        Some("°C"),
        M,
        Some(0),
    ),
    sensor(
        "ch1_humidity_pct",
        "Outdoor 1 humidity",
        HUM,
        Some("%"),
        M,
        Some(0),
    ),
    sensor(
        "ch2_temp_c",
        "Outdoor 2 temperature",
        TEMP,
        Some("°C"),
        M,
        Some(1),
    ),
    sensor(
        "ch2_humidity_pct",
        "Outdoor 2 humidity",
        HUM,
        Some("%"),
        M,
        Some(1),
    ),
    sensor(
        "ch3_temp_c",
        "Outdoor 3 temperature",
        TEMP,
        Some("°C"),
        M,
        Some(2),
    ),
    sensor(
        "ch3_humidity_pct",
        "Outdoor 3 humidity",
        HUM,
        Some("%"),
        M,
        Some(2),
    ),
    sensor(
        "pressure_hpa",
        "Pressure",
        Some("atmospheric_pressure"),
        Some("hPa"),
        M,
        None,
    ),
    sensor(
        "rain_total_mm",
        "Rain total",
        Some("precipitation"),
        Some("mm"),
        Some("total_increasing"),
        None,
    ),
    sensor(
        "wind_avg_kmh",
        "Wind speed",
        Some("wind_speed"),
        Some("km/h"),
        M,
        None,
    ),
    sensor(
        "wind_gust_kmh",
        "Wind gust",
        Some("wind_speed"),
        Some("km/h"),
        M,
        None,
    ),
    sensor(
        "wind_dir_deg",
        "Wind direction",
        None,
        Some("°"),
        None,
        None,
    ),
    // Changes with every sample, unlike the values: lets Home Assistant tell a
    // silent station from a steady reading.
    sensor("time", "Last reading", Some("timestamp"), None, None, None),
];

struct Topics {
    prefix: String,
    state: String,
    availability: String,
}

impl Topics {
    fn new(prefix: &str) -> Topics {
        Topics {
            prefix: prefix.to_string(),
            state: format!("{prefix}/state"),
            availability: format!("{prefix}/availability"),
        }
    }

    fn discovery(&self, field: &str) -> String {
        format!("homeassistant/sensor/{}/{field}/config", self.prefix)
    }
}

/// The HA discovery message (topic, payload) for one sensor.
fn discovery_message(topics: &Topics, s: &Sensor) -> (String, Value) {
    let mut payload = json!({
        "name": s.name,
        "unique_id": format!("{}_{}", topics.prefix, s.field),
        "state_topic": topics.state,
        "value_template": format!("{{{{ value_json.{} }}}}", s.field),
        "availability_topic": topics.availability,
        "device": {
            "identifiers": [topics.prefix],
            "name": "DeA Weather Station",
            "manufacturer": "De Agostini",
            "sw_version": env!("CARGO_PKG_VERSION"),
        },
    });
    if let Some(unit) = s.unit {
        payload["unit_of_measurement"] = json!(unit);
    }
    if let Some(class) = s.device_class {
        payload["device_class"] = json!(class);
    }
    if let Some(class) = s.state_class {
        payload["state_class"] = json!(class);
    }
    (topics.discovery(s.field), payload)
}

/// Discovery messages for the station-level sensors plus the announced channels.
fn discovery_messages(topics: &Topics, channels: [bool; 3]) -> Vec<(String, Value)> {
    SENSORS
        .iter()
        .filter(|s| s.channel.is_none_or(|c| channels[c]))
        .map(|s| discovery_message(topics, s))
        .collect()
}

fn channels_with_data(r: &Record) -> [bool; 3] {
    [
        r.ch1_temp_c.is_some() || r.ch1_humidity_pct.is_some(),
        r.ch2_temp_c.is_some() || r.ch2_humidity_pct.is_some(),
        r.ch3_temp_c.is_some() || r.ch3_humidity_pct.is_some(),
    ]
}

fn publish_retained(client: &Client, topic: String, payload: Vec<u8>) -> Result<(), OutputError> {
    client
        .try_publish(topic, QoS::AtLeastOnce, true, payload)
        .map_err(|e| OutputError::Mqtt(e.to_string()))
}

fn announce(client: &Client, topics: &Topics, channels: [bool; 3]) {
    if let Err(e) = publish_retained(client, topics.availability.clone(), b"online".to_vec()) {
        warn!("mqtt: could not publish availability: {e}");
    }
    for (topic, payload) in discovery_messages(topics, channels) {
        if let Err(e) = publish_retained(client, topic, payload.to_string().into_bytes()) {
            warn!("mqtt: could not publish discovery: {e}");
        }
    }
}

/// True for Home Assistant's birth message (it has just started and needs discovery again).
fn is_ha_online(topic: &str, payload: &[u8]) -> bool {
    topic == HA_STATUS && payload == b"online"
}

pub struct MqttOutput {
    client: Client,
    topics: Arc<Topics>,
    channels: Arc<Mutex<[bool; 3]>>,
}

impl MqttOutput {
    /// Starts the background connection thread and returns immediately.
    pub fn start(config: &MqttConfig) -> MqttOutput {
        let topics = Arc::new(Topics::new(&config.topic_prefix));
        let mut options = MqttOptions::new(&config.topic_prefix, &config.host, config.port);
        options.set_keep_alive(Duration::from_secs(30));
        options.set_last_will(LastWill::new(
            &topics.availability,
            "offline",
            QoS::AtLeastOnce,
            true,
        ));
        if let Some(user) = &config.user {
            options.set_credentials(user, config.password.clone().unwrap_or_default());
        }
        let (client, mut connection) = Client::new(options, QUEUE);
        let channels = Arc::new(Mutex::new([false; 3]));

        let (thread_client, thread_topics, thread_channels) =
            (client.clone(), topics.clone(), channels.clone());
        let broker = format!("{}:{}", config.host, config.port);
        thread::spawn(move || {
            for event in connection.iter() {
                match event {
                    Ok(Event::Incoming(Packet::ConnAck(_))) => {
                        info!("mqtt: connected to {broker}");
                        let known = *thread_channels.lock().unwrap_or_else(|e| e.into_inner());
                        if let Err(e) = thread_client.try_subscribe(HA_STATUS, QoS::AtMostOnce) {
                            warn!("mqtt: could not subscribe to {HA_STATUS}: {e}");
                        }
                        announce(&thread_client, &thread_topics, known);
                    }
                    Ok(Event::Incoming(Packet::Publish(p)))
                        if is_ha_online(&p.topic, &p.payload) =>
                    {
                        info!("mqtt: Home Assistant is online, re-sending discovery");
                        let known = *thread_channels.lock().unwrap_or_else(|e| e.into_inner());
                        announce(&thread_client, &thread_topics, known);
                    }
                    Ok(_) => {}
                    Err(e) => {
                        warn!("mqtt: {e}; retrying in {}s", RECONNECT_DELAY.as_secs());
                        thread::sleep(RECONNECT_DELAY);
                    }
                }
            }
        });

        MqttOutput {
            client,
            topics,
            channels,
        }
    }
}

impl Output for MqttOutput {
    fn name(&self) -> &'static str {
        "mqtt"
    }

    fn write(&mut self, record: &Record) -> Result<(), OutputError> {
        let present = channels_with_data(record);
        let new_channels: Vec<usize> = {
            let mut known = self.channels.lock().unwrap_or_else(|e| e.into_inner());
            let new: Vec<usize> = (0..3).filter(|&c| present[c] && !known[c]).collect();
            for &c in &new {
                known[c] = true;
            }
            new
        };
        for c in new_channels {
            info!(
                "mqtt: outdoor channel {} reports data, announcing it",
                c + 1
            );
            for s in SENSORS.iter().filter(|s| s.channel == Some(c)) {
                let (topic, payload) = discovery_message(&self.topics, s);
                publish_retained(&self.client, topic, payload.to_string().into_bytes())?;
            }
        }
        let state = serde_json::to_vec(record).map_err(|e| OutputError::Mqtt(e.to_string()))?;
        publish_retained(&self.client, self.topics.state.clone(), state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::FIELDS;
    use crate::record::tests::sample_record;

    #[test]
    fn every_sensor_maps_to_a_record_field() {
        for s in &SENSORS {
            assert!(
                FIELDS.contains(&s.field),
                "{} is not a record field",
                s.field
            );
        }
        assert_eq!(SENSORS.len(), FIELDS.len(), "every field is a sensor");
    }

    #[test]
    fn discovery_payload_for_temperature() {
        let topics = Topics::new("dea_reader");
        let (topic, p) = discovery_message(&topics, &SENSORS[2]);
        assert_eq!(topic, "homeassistant/sensor/dea_reader/ch1_temp_c/config");
        assert_eq!(p["unique_id"], "dea_reader_ch1_temp_c");
        assert_eq!(p["state_topic"], "dea_reader/state");
        assert_eq!(p["value_template"], "{{ value_json.ch1_temp_c }}");
        assert_eq!(p["availability_topic"], "dea_reader/availability");
        assert_eq!(p["device_class"], "temperature");
        assert_eq!(p["unit_of_measurement"], "°C");
        assert_eq!(p["device"]["identifiers"][0], "dea_reader");
    }

    #[test]
    fn rain_is_total_increasing_and_direction_has_no_device_class() {
        let topics = Topics::new("dea_reader");
        let msgs = discovery_messages(&topics, [false; 3]);
        let find = |field: &str| {
            msgs.iter()
                .find(|(t, _)| t.contains(&format!("/{field}/")))
                .map(|(_, p)| p.clone())
                .expect("sensor present")
        };
        assert_eq!(find("rain_total_mm")["state_class"], "total_increasing");
        assert!(find("wind_dir_deg").get("device_class").is_none());
        assert!(find("wind_dir_deg").get("state_class").is_none());
    }

    #[test]
    fn channels_are_announced_only_with_data() {
        let topics = Topics::new("dea_reader");
        assert_eq!(discovery_messages(&topics, [false; 3]).len(), 8);
        assert_eq!(discovery_messages(&topics, [true, false, false]).len(), 10);
        assert_eq!(channels_with_data(&sample_record()), [true, false, false]);
    }

    #[test]
    fn last_reading_is_a_timestamp_without_unit() {
        let topics = Topics::new("dea_reader");
        let msgs = discovery_messages(&topics, [false; 3]);
        let (topic, p) = msgs
            .iter()
            .find(|(t, _)| t.contains("/time/"))
            .expect("last reading sensor present");
        assert_eq!(topic, "homeassistant/sensor/dea_reader/time/config");
        assert_eq!(p["name"], "Last reading");
        assert_eq!(p["device_class"], "timestamp");
        assert_eq!(p["value_template"], "{{ value_json.time }}");
        assert!(p.get("unit_of_measurement").is_none());
        assert!(p.get("state_class").is_none());
    }

    #[test]
    fn home_assistant_birth_message_triggers_discovery() {
        assert!(is_ha_online("homeassistant/status", b"online"));
        assert!(!is_ha_online("homeassistant/status", b"offline"));
        assert!(!is_ha_online("dea_reader/state", b"online"));
    }

    #[test]
    fn state_uses_null_for_missing_values() {
        let json = serde_json::to_value(sample_record()).expect("serializes");
        assert!(json["ch2_temp_c"].is_null());
        assert!(json["rain_total_mm"].is_null());
        assert_eq!(json["pressure_hpa"], 1010);
    }
}
