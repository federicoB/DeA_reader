//! Decoding a frame into readings. Pure: no I/O, never panics.

use crate::frame::{FRAME_LEN, Frame};
use crate::readings::{Climate, Readings, Wind};

/// Decodes a validated frame into readings.
pub fn decode(frame: &Frame) -> Readings {
    let b = frame.bytes();
    let [ch1, ch2, ch3] = [3, 6, 9].map(|offset| {
        let c = climate(b, offset);
        (c.temperature_c.is_some() || c.humidity_pct.is_some()).then_some(c)
    });
    let rain_raw = u32::from(b[15] >> 4)
        | u32::from(b[16]) << 4
        | u32::from(b[17]) << 12
        | u32::from(b[18] & 0x0f) << 20;

    Readings {
        indoor: climate(b, 0),
        channels: [ch1, ch2, ch3],
        pressure_hpa: u16::from(b[18] >> 4) | u16::from(b[19]) << 4,
        rain_total_mm: rain(rain_raw),
        wind: Wind {
            avg_ms: f32::from(b[12]) * 0.2,
            gust_ms: f32::from((b[32] >> 4) | (b[33] & 0x0f) << 4) * 0.2,
            direction_deg: f32::from(b[13] >> 4) * 22.5,
        },
    }
}

/// Temperature and humidity of the sensor whose 3 bytes start at `offset`.
fn climate(b: &[u8; FRAME_LEN], offset: usize) -> Climate {
    let (lo, mid, hi) = (b[offset], b[offset + 1], b[offset + 2]);
    Climate {
        temperature_c: temperature(u16::from(hi) << 4 | u16::from(mid >> 4)),
        humidity_pct: humidity(u16::from(mid & 0x0f) << 8 | u16::from(lo)),
    }
}

/// 12-bit two's complement in tenths of a degree, valid from -50.0 to 70.0 C.
/// The range is checked on the integer: `700 as f32 * 0.1` is not exactly 70.0.
fn temperature(raw: u16) -> Option<f32> {
    let tenths = if raw & 0x800 != 0 {
        i32::from(raw) - 0x1000
    } else {
        i32::from(raw)
    };
    (-500..=700)
        .contains(&tenths)
        .then_some(tenths as f32 / 10.0)
}

/// Three BCD digits, 0 to 100 %.
fn humidity(raw: u16) -> Option<u8> {
    let digits = [(raw >> 8) & 0x0f, (raw >> 4) & 0x0f, raw & 0x0f];
    if digits.iter().any(|&d| d > 9) {
        return None;
    }
    let value = digits[0] * 100 + digits[1] * 10 + digits[2];
    u8::try_from(value).ok().filter(|&v| v <= 100)
}

/// Rain total in 0.25 mm steps; all 24 bits set means the gauge reports no data.
fn rain(raw: u32) -> Option<f32> {
    (raw != 0xFF_FFFF).then_some(raw as f32 * 0.25)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::tests::real_frame;

    #[test]
    fn decode_real_frame() {
        let r = decode(&real_frame());
        assert_eq!(
            r.indoor,
            Climate {
                temperature_c: Some(4.8),
                humidity_pct: Some(62)
            }
        );
        assert_eq!(
            r.channels[0],
            Some(Climate {
                temperature_c: Some(-4.9),
                humidity_pct: Some(63)
            })
        );
        assert_eq!(r.channels[1], None);
        assert_eq!(r.channels[2], None);
        assert_eq!(r.pressure_hpa, 1010);
        assert_eq!(r.rain_total_mm, None);
        assert_eq!(
            r.wind,
            Wind {
                avg_ms: 0.0,
                gust_ms: 0.0,
                direction_deg: 0.0
            }
        );
    }

    #[test]
    fn temperature_edges() {
        assert_eq!(temperature(0xe0c), Some(-50.0));
        assert_eq!(temperature(0xe0b), None);
        assert_eq!(temperature(0x2bc), Some(70.0));
        assert_eq!(temperature(0x2bd), None);
    }

    #[test]
    fn humidity_non_bcd_is_none() {
        assert_eq!(humidity(0xc00), None);
        assert_eq!(humidity(0x05a), None);
    }

    #[test]
    fn humidity_100_is_some() {
        assert_eq!(humidity(0x100), Some(100));
        assert_eq!(humidity(0x101), None);
    }

    #[test]
    fn rain_all_ones_is_none() {
        assert_eq!(rain(0xFF_FFFF), None);
        assert_eq!(rain(1234), Some(308.5));
    }
}
