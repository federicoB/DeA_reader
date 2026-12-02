//! Replay mode: serves `.packets` files instead of the USB station, so the
//! whole program can run without the hardware.

use std::fs;
use std::path::Path;

use crate::frame::parse_packets;
use crate::station::{Packet, Station, StationError};

pub struct ReplayStation {
    reads: Vec<Vec<Packet>>,
    next: usize,
}

impl ReplayStation {
    /// Loads every `.packets` file in `dir`, in name order.
    pub fn open(dir: &Path) -> Result<ReplayStation, StationError> {
        let err = |e: String| StationError::Replay(format!("{}: {e}", dir.display()));
        let mut files: Vec<_> = fs::read_dir(dir)
            .map_err(|e| err(e.to_string()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|ext| ext == "packets"))
            .collect();
        files.sort();
        let reads = files
            .iter()
            .map(|p| {
                fs::read_to_string(p)
                    .map_err(|e| e.to_string())
                    .and_then(|t| parse_packets(&t))
                    .map_err(|e| err(format!("{}: {e}", p.display())))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if reads.is_empty() {
            return Err(err("no .packets files".into()));
        }
        Ok(ReplayStation { reads, next: 0 })
    }
}

impl Station for ReplayStation {
    /// Each file is served twice in a row (the pair of reads behind one
    /// sample), then the next file; after the last file it starts over.
    fn read(&mut self) -> Result<Vec<Packet>, StationError> {
        let read = self.reads[(self.next / 2) % self.reads.len()].clone();
        self.next = self.next.wrapping_add(1);
        Ok(read)
    }
}
