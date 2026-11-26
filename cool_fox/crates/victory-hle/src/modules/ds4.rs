//! Sony pads (DualShock 4, DualSense) read straight from HID, for hosts
//! without an XInput driver for them. A thread of ours finds the first one
//! (rechecking every two seconds while there is none), reads its input
//! reports and keeps the newest state; `VICTORY_DS4=0` turns it off.
//!
//! Reports: DualShock 4 USB and Bluetooth basic (id 0x01: sticks at bytes
//! 1-4, hat and face at 5, shoulders and menu at 6, PS and pad at 7,
//! triggers at 8-9), DualShock 4 Bluetooth full (id 0x11: the same two bytes
//! on); DualSense USB (id 0x01, 64 bytes: sticks 1-4, triggers 5-6, hat and
//! face 8, shoulders and menu 9, PS and pad 10), DualSense Bluetooth full
//! (id 0x31: the same one byte on) and basic (id 0x01, 10 bytes: the
//! DualShock 4 layout).

use std::sync::Mutex;
use std::time::Duration;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
    SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
    SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{HIDD_ATTRIBUTES, HidD_GetAttributes, HidD_GetHidGuid};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile,
};

/// A Sony pad's state, in the console's terms.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Sony {
    pub(crate) cross: bool,
    pub(crate) circle: bool,
    pub(crate) square: bool,
    pub(crate) triangle: bool,
    pub(crate) l1: bool,
    pub(crate) r1: bool,
    pub(crate) l3: bool,
    pub(crate) r3: bool,
    pub(crate) options: bool,
    pub(crate) share: bool,
    pub(crate) up: bool,
    pub(crate) down: bool,
    pub(crate) left: bool,
    pub(crate) right: bool,
    /// 0..=1.
    pub(crate) l2: f32,
    pub(crate) r2: f32,
    /// -1..=1, up positive.
    pub(crate) lx: f32,
    pub(crate) ly: f32,
    pub(crate) rx: f32,
    pub(crate) ry: f32,
}

const SONY: u16 = 0x054C;
/// DualShock 4 (both models, the wireless adapter), DualSense, DualSense Edge.
const DUALSHOCK4: [u16; 3] = [0x05C4, 0x09CC, 0x0BA0];
const DUALSENSE: [u16; 2] = [0x0CE6, 0x0DF2];

static NEWEST: Mutex<Option<Sony>> = Mutex::new(None);

/// The newest state of the connected Sony pad, if there is one.
pub(crate) fn state() -> Option<Sony> {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        if std::env::var_os("VICTORY_DS4").is_some_and(|v| v == "0") {
            return;
        }
        let _ = std::thread::Builder::new().name("victory-ds4".into()).spawn(run);
    });
    *NEWEST.lock().unwrap_or_else(|e| e.into_inner())
}

fn run() {
    loop {
        match open() {
            Some((handle, dualsense)) => {
                tracing::info!(dualsense, "a Sony pad is read as the first gamepad (VICTORY_DS4=0 turns this off)");
                read_all(handle, dualsense);
                // SAFETY: our handle.
                unsafe { CloseHandle(handle) };
                *NEWEST.lock().unwrap_or_else(|e| e.into_inner()) = None;
                tracing::info!("the Sony pad is gone");
            }
            None => std::thread::sleep(Duration::from_secs(2)),
        }
    }
}

/// Reads reports until the pad goes away.
fn read_all(handle: HANDLE, dualsense: bool) {
    let mut buffer = [0u8; 1024];
    loop {
        let mut read = 0u32;
        // SAFETY: our handle and buffer; a blocking read.
        let ok = unsafe {
            ReadFile(handle, buffer.as_mut_ptr(), buffer.len() as u32, &mut read, std::ptr::null_mut())
        };
        if ok == 0 || read == 0 {
            return;
        }
        if let Some(s) = parse(&buffer[..read as usize], dualsense) {
            *NEWEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
        }
    }
}

/// One input report as a state; `None` for other reports.
pub(crate) fn parse(r: &[u8], dualsense: bool) -> Option<Sony> {
    // (offset of the left stick's x, DualSense full layout)
    let (at, full_dualsense) = match (r.first()?, dualsense, r.len()) {
        (0x01, true, n) if n >= 11 && n > 20 => (1, true),
        (0x31, true, n) if n >= 12 => (2, true),
        (0x01, _, n) if n >= 10 => (1, false),
        (0x11, false, n) if n >= 12 => (3, false),
        _ => return None,
    };
    let stick = |v: u8| (f32::from(v) - 127.5) / 127.5;
    let (lx, ly, rx, ry) = (r[at], r[at + 1], r[at + 2], r[at + 3]);
    let (face, menu, l2, r2) = if full_dualsense {
        (r[at + 7], r[at + 8], r[at + 4], r[at + 5])
    } else {
        (r[at + 4], r[at + 5], r[at + 7], r[at + 8])
    };
    let hat = face & 0x0F;
    Some(Sony {
        square: face & 0x10 != 0,
        cross: face & 0x20 != 0,
        circle: face & 0x40 != 0,
        triangle: face & 0x80 != 0,
        l1: menu & 0x01 != 0,
        r1: menu & 0x02 != 0,
        share: menu & 0x10 != 0,
        options: menu & 0x20 != 0,
        l3: menu & 0x40 != 0,
        r3: menu & 0x80 != 0,
        up: matches!(hat, 7 | 0 | 1),
        right: matches!(hat, 1..=3),
        down: matches!(hat, 3..=5),
        left: matches!(hat, 5..=7),
        l2: f32::from(l2) / 255.0,
        r2: f32::from(r2) / 255.0,
        lx: stick(lx),
        ly: -stick(ly),
        rx: stick(rx),
        ry: -stick(ry),
    })
}

/// The first Sony pad among the HID devices: its handle and whether it is
/// a DualSense.
fn open() -> Option<(HANDLE, bool)> {
    // SAFETY: plain SetupAPI enumeration of present HID interfaces; every
    // buffer is ours and sized as the calls ask.
    unsafe {
        let mut guid = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set as isize == -1 {
            return None;
        }
        let mut found = None;
        for index in 0.. {
            let mut iface: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            iface.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, index, &mut iface) == 0 {
                break;
            }
            let mut needed = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &iface, std::ptr::null_mut(), 0, &mut needed, std::ptr::null_mut());
            if needed == 0 {
                continue;
            }
            let mut storage = vec![0u64; (needed as usize).div_ceil(8)];
            let detail = storage.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &iface, detail, needed, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                continue;
            }
            let path = (&raw const (*detail).DevicePath).cast::<u16>();
            let handle = CreateFileW(
                path,
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            );
            if handle == INVALID_HANDLE_VALUE {
                continue;
            }
            let mut attributes: HIDD_ATTRIBUTES = std::mem::zeroed();
            attributes.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
            let sony = HidD_GetAttributes(handle, &mut attributes) && attributes.VendorID == SONY;
            let product = attributes.ProductID;
            if sony && (DUALSHOCK4.contains(&product) || DUALSENSE.contains(&product)) {
                found = Some((handle, DUALSENSE.contains(&product)));
                break;
            }
            CloseHandle(handle);
        }
        SetupDiDestroyDeviceInfoList(set);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    /// With a pad plugged in: `cargo test -p victory-hle -- --ignored live_sony_pad --nocapture`.
    #[test]
    #[ignore]
    fn live_sony_pad() {
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(4) {
            if let Some(s) = super::state() {
                println!("{s:?}");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("no Sony pad read");
    }

    #[test]
    fn a_dualshock4_usb_report_reads_cross_up_and_full_triggers() {
        let mut r = [0u8; 64];
        r[0] = 0x01;
        r[1..5].copy_from_slice(&[128, 0, 128, 255]);
        r[5] = 0x20; // hat 0 (up), cross
        r[6] = 0x01 | 0x20; // L1, options
        r[8] = 255;
        let s = parse(&r, false).unwrap();
        assert!(s.cross && s.up && !s.down && s.l1 && s.options && !s.circle);
        assert!(s.ly > 0.99 && s.ry < -0.99 && s.lx.abs() < 0.01);
        assert_eq!(s.l2, 1.0);
        // nothing pressed: hat 8
        r[5] = 0x08;
        let s = parse(&r, false).unwrap();
        assert!(!s.up && !s.down && !s.left && !s.right && !s.cross);
    }

    #[test]
    fn a_dualsense_usb_report_reads_its_own_layout() {
        let mut r = [0u8; 64];
        r[0] = 0x01;
        r[1..5].copy_from_slice(&[255, 128, 0, 128]);
        r[5] = 200; // L2
        r[8] = 0x40 | 0x02; // circle, hat 2 (right)
        r[9] = 0x80; // R3
        let s = parse(&r, true).unwrap();
        assert!(s.circle && s.right && s.r3 && !s.cross);
        assert!(s.lx > 0.99 && s.rx < -0.99);
        assert!((s.l2 - 200.0 / 255.0).abs() < 1e-6);
    }
}
