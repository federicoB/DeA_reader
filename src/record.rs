//! One sample as a flat record: the single definition of the output fields,
//! shared by the CSV columns, the MQTT state message and HA discovery.

use std::time::SystemTime;

use serde::Serialize;

use crate::readings::{Climate, Readings};
use crate::time::rfc3339_utc;

const MS_TO_KMH: f32 = 3.6;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Record {
    pub time: String,
    pub indoor_temp_c: Option<f32>,
    pub indoor_humidity_pct: Option<u8>,
    pub ch1_temp_c: Option<f32>,
    pub ch1_humidity_pct: Option<u8>,
    pub ch2_temp_c: Option<f32>,
    pub ch2_humidity_pct: Option<u8>,
    pub ch3_temp_c: Option<f32>,
    pub ch3_humidity_pct: Option<u8>,
    pub pressure_hpa: u16,
    pub rain_total_mm: Option<f32>,
    pub wind_avg_kmh: f32,
    pub wind_gust_kmh: f32,
    pub wind_dir_deg: f32,
}

/// Field names in CSV column order. Must match the struct above.
pub const FIELDS: [&str; 14] = [
    "time",
    "indoor_temp_c",
    "indoor_humidity_pct",
    "ch1_temp_c",
    "ch1_humidity_pct",
    "ch2_temp_c",
    "ch2_humidity_pct",
    "ch3_temp_c",
    "ch3_humidity_pct",
    "pressure_hpa",
    "rain_total_mm",
    "wind_avg_kmh",
    "wind_gust_kmh",
    "wind_dir_deg",
];

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

impl Record {
    pub fn new(time: SystemTime, r: &Readings) -> Record {
        let temp = |c: &Option<Climate>| c.as_ref().and_then(|c| c.temperature_c).map(round1);
        let hum = |c: &Option<Climate>| c.as_ref().and_then(|c| c.humidity_pct);
        let [ch1, ch2, ch3] = &r.channels;
        Record {
            time: rfc3339_utc(time),
            indoor_temp_c: r.indoor.temperature_c.map(round1),
            indoor_humidity_pct: r.indoor.humidity_pct,
            ch1_temp_c: temp(ch1),
            ch1_humidity_pct: hum(ch1),
            ch2_temp_c: temp(ch2),
            ch2_humidity_pct: hum(ch2),
            ch3_temp_c: temp(ch3),
            ch3_humidity_pct: hum(ch3),
            pressure_hpa: r.pressure_hpa,
            rain_total_mm: r.rain_total_mm.map(round2),
            wind_avg_kmh: round1(r.wind.avg_ms * MS_TO_KMH),
            wind_gust_kmh: round1(r.wind.gust_ms * MS_TO_KMH),
            wind_dir_deg: round1(r.wind.direction_deg),
        }
    }

    /// Values as text in `FIELDS` order; a missing value is an empty string.
    pub fn values(&self) -> [String; 14] {
        fn opt<T: ToString>(v: Option<T>) -> String {
            v.map(|v| v.to_string()).unwrap_or_default()
        }
        [
            self.time.clone(),
            opt(self.indoor_temp_c),
            opt(self.indoor_humidity_pct),
            opt(self.ch1_temp_c),
            opt(self.ch1_humidity_pct),
            opt(self.ch2_temp_c),
            opt(self.ch2_humidity_pct),
            opt(self.ch3_temp_c),
            opt(self.ch3_humidity_pct),
            self.pressure_hpa.to_string(),
            opt(self.rain_total_mm),
            self.wind_avg_kmh.to_string(),
            self.wind_gust_kmh.to_string(),
            self.wind_dir_deg.to_string(),
        ]
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::readings::Wind;
    use std::time::{Duration, UNIX_EPOCH};

    pub(crate) fn sample_readings() -> Readings {
        Readings {
            indoor: Climate {
                temperature_c: Some(4.8),
                humidity_pct: Some(62),
            },
            channels: [
                Some(Climate {
                    temperature_c: Some(-4.9),
                    humidity_pct: Some(63),
                }),
                None,
                None,
            ],
            pressure_hpa: 1010,
            rain_total_mm: None,
            wind: Wind {
                avg_ms: 5.0,
                gust_ms: 8.0,
                direction_deg: 112.5,
            },
        }
    }

    pub(crate) fn sample_record() -> Record {
        Record::new(
            UNIX_EPOCH + Duration::from_secs(1_796_247_305),
            &sample_readings(),
        )
    }

    #[test]
    fn converts_and_flattens() {
        let r = sample_record();
        assert_eq!(r.time, "2026-12-02T21:35:05Z");
        assert_eq!(r.ch1_temp_c, Some(-4.9));
        assert_eq!(r.ch2_temp_c, None);
        assert_eq!(r.wind_avg_kmh, 18.0);
        assert_eq!(r.wind_gust_kmh, 28.8);
    }

    #[test]
    fn values_follow_fields_and_leave_missing_empty() {
        let v = sample_record().values();
        assert_eq!(v[0], "2026-12-02T21:35:05Z");
        assert_eq!(v[3], "-4.9");
        assert_eq!(v[5], "");
        assert_eq!(v[10], "");
        assert_eq!(v[13], "112.5");
    }

    #[test]
    fn fields_match_serialized_names() {
        let json = serde_json::to_value(sample_record()).expect("serializes");
        let keys: Vec<&str> = json
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        let mut fields = FIELDS.to_vec();
        let mut keys_sorted = keys.clone();
        fields.sort_unstable();
        keys_sorted.sort_unstable();
        assert_eq!(fields, keys_sorted);
    }
}
