//! End to end without hardware: replayed fixtures -> acquire -> CSV.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use dea_reader::acquire::acquire;
use dea_reader::output::Output;
use dea_reader::output::csv::{CsvOutput, FILE_NAME};
use dea_reader::record::Record;
use dea_reader::replay::ReplayStation;

#[test]
fn replayed_fixtures_end_up_in_csv() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dir = std::env::temp_dir().join(format!("dea_replay_test_{}", std::process::id()));
    fs::create_dir_all(&dir).expect("temp dir");

    let mut station = ReplayStation::open(&fixtures).expect("fixtures load");
    let mut csv = CsvOutput::new(&dir);
    let mut samples = 0;
    for _ in 0..12 {
        if let Ok(readings) = acquire(&mut station, 5, Duration::ZERO) {
            csv.write(&Record::new(SystemTime::now(), &readings))
                .expect("csv write");
            samples += 1;
        }
    }

    let text = fs::read_to_string(dir.join(FILE_NAME)).expect("csv exists");
    assert_eq!(
        text.lines().count(),
        samples + 1,
        "header plus one row per sample"
    );
    assert!(
        samples >= 9,
        "only {samples} valid samples from the fixtures"
    );
    assert!(
        text.contains(",308.5,"),
        "synth_rain_valid should appear: {text}"
    );
    fs::remove_dir_all(&dir).ok();
}
