//! CSV output: `<DATA_FOLDER>/readings.csv`, one row per sample, with a header.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::{Output, OutputError};
use crate::record::{FIELDS, Record};

pub const FILE_NAME: &str = "readings.csv";

pub struct CsvOutput {
    path: PathBuf,
}

impl CsvOutput {
    pub fn new(data_folder: &Path) -> CsvOutput {
        CsvOutput {
            path: data_folder.join(FILE_NAME),
        }
    }
}

impl Output for CsvOutput {
    fn name(&self) -> &'static str {
        "csv"
    }

    fn write(&mut self, record: &Record) -> Result<(), OutputError> {
        let err = |source| OutputError::Csv {
            path: self.path.display().to_string(),
            source,
        };
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(err)?;
        let mut text = String::new();
        if file.metadata().map_err(err)?.len() == 0 {
            text.push_str(&FIELDS.join(","));
            text.push('\n');
        }
        text.push_str(&record.values().join(","));
        text.push('\n');
        // one write per sample, so a crash never leaves half a row behind a full one
        file.write_all(text.as_bytes()).map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::tests::sample_record;
    use std::fs;

    #[test]
    fn writes_header_once_then_rows() {
        let dir = std::env::temp_dir().join(format!("dea_csv_test_{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        let mut out = CsvOutput::new(&dir);
        out.write(&sample_record()).expect("first write");
        out.write(&sample_record()).expect("second write");

        let text = fs::read_to_string(dir.join(FILE_NAME)).expect("read back");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("time,indoor_temp_c,indoor_humidity_pct,ch1_temp_c"));
        assert_eq!(
            lines[1],
            "2026-12-02T21:35:05Z,4.8,62,-4.9,63,,,,,1010,,18,28.8,112.5"
        );
        assert_eq!(lines[1], lines[2]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_folder_is_an_error_not_a_panic() {
        let mut out = CsvOutput::new(Path::new("/nonexistent/dea_reader"));
        assert!(out.write(&sample_record()).is_err());
    }
}
