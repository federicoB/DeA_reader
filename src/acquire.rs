//! Turning station reads into one validated sample.

use std::thread::sleep;
use std::time::Duration;

use log::debug;

use crate::decode::decode;
use crate::frame::{assemble, frames_match};
use crate::readings::Readings;
use crate::station::{Station, StationError};

#[derive(Debug, thiserror::Error)]
pub enum AcquireError {
    #[error(transparent)]
    Station(#[from] StationError),
    #[error("no valid sample after {0} attempts")]
    NoValidSample(u32),
}

/// Reads until two consecutive reads give matching frames, at most `attempts`
/// times, waiting `pause` between reads. The station's first answer after
/// idle is normally empty, so one failed attempt per poll is expected.
pub fn acquire(
    station: &mut dyn Station,
    attempts: u32,
    pause: Duration,
) -> Result<Readings, AcquireError> {
    for attempt in 1..=attempts {
        let first = match assemble(&station.read()?) {
            Ok(frame) => frame,
            Err(e) => {
                debug!("attempt {attempt}: first read rejected: {e}");
                sleep(pause);
                continue;
            }
        };
        sleep(pause);
        match assemble(&station.read()?) {
            Ok(second) if frames_match(&first, &second) => return Ok(decode(&second)),
            Ok(_) => debug!("attempt {attempt}: the two reads differ"),
            Err(e) => debug!("attempt {attempt}: second read rejected: {e}"),
        }
        sleep(pause);
    }
    Err(AcquireError::NoValidSample(attempts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::tests::REAL;
    use crate::station::Packet;

    /// Serves a scripted list of reads, then fails.
    struct Scripted(Vec<Vec<Packet>>);

    impl Station for Scripted {
        fn read(&mut self) -> Result<Vec<Packet>, StationError> {
            if self.0.is_empty() {
                return Err(StationError::Replay("script exhausted".into()));
            }
            Ok(self.0.remove(0))
        }
    }

    fn real() -> Vec<Packet> {
        REAL.to_vec()
    }

    #[test]
    fn empty_first_read_then_valid_pair() {
        let mut s = Scripted(vec![vec![], real(), real()]);
        let r = acquire(&mut s, 3, Duration::ZERO).expect("sample");
        assert_eq!(r.pressure_hpa, 1010);
    }

    #[test]
    fn mismatching_pair_is_retried() {
        let mut changed = real();
        changed[1][3] = 0x00; // channel 1 data differs
        let mut s = Scripted(vec![real(), changed, real(), real()]);
        assert!(acquire(&mut s, 3, Duration::ZERO).is_ok());
    }

    #[test]
    fn gives_up_after_attempts() {
        let mut s = Scripted(vec![vec![], vec![], vec![]]);
        assert!(matches!(
            acquire(&mut s, 3, Duration::ZERO),
            Err(AcquireError::NoValidSample(3))
        ));
    }

    #[test]
    fn station_errors_are_returned() {
        let mut s = Scripted(vec![]);
        assert!(matches!(
            acquire(&mut s, 3, Duration::ZERO),
            Err(AcquireError::Station(_))
        ));
    }
}
