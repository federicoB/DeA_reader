//! Assembling station packets into a frame, and checking two frames agree.

/// Length of a complete frame of payload bytes.
pub const FRAME_LEN: usize = 64;

/// A complete 64-byte frame, guaranteed to be fully populated.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame([u8; FRAME_LEN]);

impl Frame {
    pub fn bytes(&self) -> &[u8; FRAME_LEN] {
        &self.0
    }
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum FrameError {
    #[error("read too short: {0} payload bytes, need {FRAME_LEN}")]
    TooShort(usize),
    #[error("packet declares {0} payload bytes, at most 7 allowed")]
    BadLength(u8),
}

/// Joins the payloads of a read's packets (byte 0 = payload length) into a frame.
pub fn assemble(packets: &[[u8; 8]]) -> Result<Frame, FrameError> {
    let mut bytes = [0u8; FRAME_LEN];
    let mut len = 0;
    for packet in packets {
        if len == FRAME_LEN {
            break; // the rest is the next frame starting again
        }
        let size = packet[0];
        let payload = packet
            .get(1..=usize::from(size))
            .ok_or(FrameError::BadLength(size))?;
        let take = payload.len().min(FRAME_LEN - len);
        bytes[len..len + take].copy_from_slice(&payload[..take]);
        len += take;
    }
    if len < FRAME_LEN {
        return Err(FrameError::TooShort(len));
    }
    Ok(Frame(bytes))
}

/// Parses the text form of a read: one packet per line as 8 hex bytes;
/// blank lines and lines starting with `#` are ignored.
pub fn parse_packets(text: &str) -> Result<Vec<[u8; 8]>, String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let bytes = line
                .split_whitespace()
                .map(|h| u8::from_str_radix(h, 16).map_err(|e| format!("{line:?}: {e}")))
                .collect::<Result<Vec<u8>, String>>()?;
            <[u8; 8]>::try_from(bytes).map_err(|_| format!("{line:?}: expected 8 bytes"))
        })
        .collect()
}

/// True when two frames carry the same sample. Compares bytes 0..33,
/// ignoring the station clock in bytes 21..=30.
pub fn frames_match(a: &Frame, b: &Frame) -> bool {
    const COMPARED: std::ops::Range<usize> = 0..33;
    const CLOCK: std::ops::RangeInclusive<usize> = 21..=30;
    COMPARED
        .filter(|i| !CLOCK.contains(i))
        .all(|i| a.0[i] == b.0[i])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Real read captured from the station on 2026-12-01 at 20:57:14.
    pub(crate) const REAL: [[u8; 8]; 10] = [
        [0x01, 0x62, 0, 0, 0, 0, 0, 0],
        [0x07, 0x00, 0x03, 0x63, 0xf0, 0xfc, 0x00, 0x0c],
        [0x07, 0xc0, 0x00, 0x0c, 0xc0, 0x00, 0x0c, 0x00],
        [0x07, 0xfa, 0xff, 0xff, 0x2f, 0x3f, 0x42, 0x00],
        [0x07, 0x00, 0x01, 0x01, 0x10, 0x61, 0x15, 0x12],
        [0x07, 0xc0, 0x26, 0xf0, 0x01, 0x00, 0x00, 0x00],
        [0x07, 0, 0, 0, 0, 0, 0, 0],
        [0x07, 0, 0, 0, 0, 0, 0, 0],
        [0x07, 0, 0, 0, 0, 0, 0, 0],
        [0x07, 0, 0, 0, 0, 0, 0, 0],
    ];

    pub(crate) fn real_frame() -> Frame {
        assemble(&REAL).expect("real read assembles")
    }

    fn with_byte(frame: &Frame, index: usize) -> Frame {
        let mut bytes = *frame.bytes();
        bytes[index] ^= 0xff;
        Frame(bytes)
    }

    #[test]
    fn assemble_real_read() {
        let frame = real_frame();
        assert_eq!(frame.bytes()[0], 0x62);
        assert_eq!(frame.bytes()[3], 0x63);
        assert_eq!(frame.bytes()[19], 0x3f);
    }

    #[test]
    fn assemble_empty_is_too_short() {
        assert_eq!(assemble(&[]), Err(FrameError::TooShort(0)));
    }

    #[test]
    fn assemble_rejects_size_over_7() {
        let mut packets = REAL;
        packets[1][0] = 0xff;
        assert_eq!(assemble(&packets), Err(FrameError::BadLength(0xff)));
    }

    #[test]
    fn assemble_truncates_extra_packet() {
        let mut packets = REAL.to_vec();
        packets.push([0x01, 0x62, 0, 0, 0, 0, 0, 0]);
        assert_eq!(assemble(&packets), Ok(real_frame()));
    }

    #[test]
    fn frames_match_ignores_clock() {
        let a = real_frame();
        assert!(frames_match(&a, &with_byte(&a, 25)));
    }

    #[test]
    fn frames_mismatch_on_data() {
        let a = real_frame();
        assert!(!frames_match(&a, &with_byte(&a, 5)));
    }

    #[test]
    fn frames_match_ignores_tail() {
        let a = real_frame();
        assert!(frames_match(&a, &with_byte(&a, 40)));
    }
}
