//! Runs every tests/fixtures/<case>.packets file through assembly and
//! decoding and compares the result with <case>.json (the shared contract).

use std::fs;
use std::path::Path;

use dea_reader::decode::decode;
use dea_reader::frame::{FrameError, assemble, parse_packets};
use dea_reader::readings::{Climate, Readings};
use serde_json::Value;

const TOLERANCE: f64 = 0.05;
const MIN_FIXTURES: usize = 12;

/// Compares an optional number with a JSON value (`null` means `None`).
fn check(errors: &mut Vec<String>, field: &str, expected: &Value, actual: Option<f64>) {
    match (expected.as_f64(), actual) {
        (None, None) if expected.is_null() => {}
        (Some(e), Some(a)) if (e - a).abs() <= TOLERANCE => {}
        _ => errors.push(format!("{field}: expected {expected}, got {actual:?}")),
    }
}

fn check_climate(errors: &mut Vec<String>, field: &str, expected: &Value, actual: &Climate) {
    check(
        errors,
        &format!("{field}.temperature_c"),
        &expected["temperature_c"],
        actual.temperature_c.map(f64::from),
    );
    check(
        errors,
        &format!("{field}.humidity_pct"),
        &expected["humidity_pct"],
        actual.humidity_pct.map(f64::from),
    );
}

fn check_readings(errors: &mut Vec<String>, expected: &Value, r: &Readings) {
    check_climate(errors, "indoor", &expected["indoor"], &r.indoor);
    for (i, actual) in r.channels.iter().enumerate() {
        let exp = &expected["channels"][i];
        let field = format!("channels[{i}]");
        match actual {
            None if exp.is_null() => {}
            None => errors.push(format!("{field}: expected a reading, got null")),
            Some(_) if exp.is_null() => {
                errors.push(format!("{field}: expected null, got a reading"))
            }
            Some(c) => check_climate(errors, &field, exp, c),
        }
    }
    check(
        errors,
        "pressure_hpa",
        &expected["pressure_hpa"],
        Some(f64::from(r.pressure_hpa)),
    );
    check(
        errors,
        "rain_total_mm",
        &expected["rain_total_mm"],
        r.rain_total_mm.map(f64::from),
    );
    let wind = &expected["wind"];
    check(
        errors,
        "wind.avg_ms",
        &wind["avg_ms"],
        Some(f64::from(r.wind.avg_ms)),
    );
    check(
        errors,
        "wind.gust_ms",
        &wind["gust_ms"],
        Some(f64::from(r.wind.gust_ms)),
    );
    check(
        errors,
        "wind.direction_deg",
        &wind["direction_deg"],
        Some(f64::from(r.wind.direction_deg)),
    );
}

fn run_case(packets_path: &Path) -> Vec<String> {
    let mut errors = Vec::new();
    let packets = match fs::read_to_string(packets_path)
        .map_err(|e| e.to_string())
        .and_then(|t| parse_packets(&t))
    {
        Ok(p) => p,
        Err(e) => return vec![format!("bad .packets file: {e}")],
    };
    let expected: Value = match fs::read_to_string(packets_path.with_extension("json"))
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(v) => v,
        Err(e) => return vec![format!("bad .json file: {e}")],
    };

    match (expected["valid"].as_bool(), assemble(&packets)) {
        (Some(true), Ok(frame)) => check_readings(&mut errors, &expected, &decode(&frame)),
        (Some(false), Err(err)) => {
            let reason = match err {
                FrameError::TooShort(_) => "too_short",
                FrameError::BadLength(_) => "bad_length",
            };
            if expected["reason"] != reason {
                errors.push(format!(
                    "expected rejection {}, got {reason}",
                    expected["reason"]
                ));
            }
        }
        (Some(true), Err(err)) => errors.push(format!("expected a valid read, got {err}")),
        (Some(false), Ok(_)) => errors.push(format!(
            "expected rejection {}, got a valid frame",
            expected["reason"]
        )),
        (None, _) => errors.push("missing \"valid\" in .json".into()),
    }
    errors
}

#[test]
fn all_fixtures_pass() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut cases: Vec<_> = fs::read_dir(&dir)
        .expect("fixtures directory")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|ext| ext == "packets"))
        .collect();
    cases.sort();

    let failures: Vec<String> = cases
        .iter()
        .flat_map(|path| {
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            run_case(path)
                .into_iter()
                .map(move |e| format!("{name}: {e}"))
        })
        .collect();

    assert!(
        cases.len() >= MIN_FIXTURES,
        "only {} fixtures found",
        cases.len()
    );
    assert!(
        failures.is_empty(),
        "{} fixture failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
