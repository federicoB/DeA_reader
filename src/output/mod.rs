//! Where samples go. Each enabled output gets every sample; a failing
//! output is logged by the caller and never stops the others.

pub mod csv;
pub mod mqtt;

use crate::record::Record;

#[derive(Debug, thiserror::Error)]
pub enum OutputError {
    #[error("CSV {path}: {source}")]
    Csv {
        path: String,
        source: std::io::Error,
    },
    #[error("MQTT: {0}")]
    Mqtt(String),
}

pub trait Output {
    fn name(&self) -> &'static str;
    fn write(&mut self, record: &Record) -> Result<(), OutputError>;
}
