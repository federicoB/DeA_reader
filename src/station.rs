//! Sources of raw station reads: the USB station itself, or replayed files.

use std::thread::sleep;
use std::time::Duration;

use log::{debug, info};
use rusb::{DeviceHandle, GlobalContext};

pub type Packet = [u8; 8];

pub const VENDOR_ID: u16 = 0x1130;
pub const PRODUCT_ID: u16 = 0x6880;

/// Realtime data request, sent as a HID SET_REPORT.
const COMMAND: [u8; 8] = [0x02, 0xff, 0xaf, 0xb8, 0x8c, 0x0a, 0xf6, 0xbc];
const INTERFACE: u8 = 0;
const ENDPOINT_IN: u8 = 0x81;
/// Reads keep at most this many packets; extra packets are drained and ignored.
const MAX_PACKETS: usize = 16;

#[derive(Debug, thiserror::Error)]
pub enum StationError {
    #[error("station not found (USB {VENDOR_ID:04x}:{PRODUCT_ID:04x})")]
    NotFound,
    #[error("USB error: {0}")]
    Usb(#[from] rusb::Error),
    #[error("replay: {0}")]
    Replay(String),
}

/// Something that answers one realtime request with a list of 8-byte packets.
pub trait Station {
    fn read(&mut self) -> Result<Vec<Packet>, StationError>;
}

pub struct UsbStation {
    handle: DeviceHandle<GlobalContext>,
}

impl UsbStation {
    pub fn open() -> Result<UsbStation, StationError> {
        let handle =
            rusb::open_device_with_vid_pid(VENDOR_ID, PRODUCT_ID).ok_or(StationError::NotFound)?;
        // Not supported on every platform; the claim below reports real problems.
        let _ = handle.set_auto_detach_kernel_driver(true);
        handle.claim_interface(INTERFACE)?;
        handle.set_alternate_setting(INTERFACE, 0)?;
        info!("station opened (USB {VENDOR_ID:04x}:{PRODUCT_ID:04x})");
        Ok(UsbStation { handle })
    }
}

impl Station for UsbStation {
    fn read(&mut self) -> Result<Vec<Packet>, StationError> {
        // A read cut short by a timeout leaves the rest of its frame queued in
        // the device; discard it so this read starts at a frame boundary.
        let mut stale = [0u8; 8];
        let mut discarded = 0;
        while discarded < MAX_PACKETS {
            match self
                .handle
                .read_interrupt(ENDPOINT_IN, &mut stale, Duration::from_millis(10))
            {
                Ok(_) => discarded += 1,
                Err(rusb::Error::Timeout) => break,
                Err(e) => return Err(e.into()),
            }
        }
        if discarded > 0 {
            debug!("discarded {discarded} stale packets");
        }

        // bmRequestType 0x21 (class, interface, host to device), SET_REPORT, output report 0
        self.handle
            .write_control(0x21, 0x09, 0x0200, 0, &COMMAND, Duration::from_secs(1))?;
        sleep(Duration::from_millis(500));

        let mut packets = Vec::new();
        let mut packet = [0u8; 8];
        loop {
            match self
                .handle
                .read_interrupt(ENDPOINT_IN, &mut packet, Duration::from_millis(50))
            {
                Ok(8) => {
                    if packets.len() < MAX_PACKETS {
                        packets.push(packet);
                    }
                    sleep(Duration::from_millis(20));
                }
                Ok(_) | Err(rusb::Error::Timeout) => break,
                Err(e) => return Err(e.into()),
            }
        }
        debug!("read {} packets", packets.len());
        Ok(packets)
    }
}
