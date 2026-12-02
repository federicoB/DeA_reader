//! Decoded station readings. Missing values are `None`, never sentinels.

use serde::Serialize;

/// Temperature and humidity from one thermo-hygrometer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Climate {
    pub temperature_c: Option<f32>,
    pub humidity_pct: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Wind {
    pub avg_ms: f32,
    pub gust_ms: f32,
    pub direction_deg: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Readings {
    pub indoor: Climate,
    /// Outdoor channels 1, 2 and 3; `None` when a channel reports nothing valid.
    pub channels: [Option<Climate>; 3],
    pub pressure_hpa: u16,
    pub rain_total_mm: Option<f32>,
    pub wind: Wind,
}
