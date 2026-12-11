//! macOS: IOHIDManager with minimal hand-written FFI (no `io-kit-sys` or
//! `core-foundation`, which are not in the offline cache).
//!
//! PROOF STATE: compiled on macOS only (CI `macos-latest`). On Linux this
//! module only gets a type-check with `RUSTFLAGS="--cfg dualdesk_macos_check"`,
//! with no link and no execution. Never run against an IOHIDDevice.
//!
//! Same rules as Linux: `list` only reads properties (does not call
//! `IOHIDDeviceOpen`); `open` requires an [`Approved`] present in discovery, Logitech
//! and with a HID++ usage page (0xFF00 receiver/USB, 0xFF43 BLE). The handle may only
//! be used on the thread that opened it (thread run loop; `!Send` type).
#![allow(unsafe_code)]

use crate::backend::{authorize, Approved, DeviceBackend, RawReport};
use crate::discovery::{
    classify, iohid_path, DiscoveryError, HidId, HidNode, BUS_BLUETOOTH, BUS_USB,
};
use crate::error::{io_ioreturn, open_ioreturn, IoFault, OpenError};
use std::collections::VecDeque;
use std::ffi::{c_char, c_void, CString};
use std::time::{Duration, Instant};

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFSetRef = *const c_void;
type CFRunLoopRef = *const c_void;
type CFIndex = isize;
type CFTypeID = usize;
type IOHIDManagerRef = *mut c_void;
type IOHIDDeviceRef = *mut c_void;
type IOReturn = i32;

type ReportCallback = extern "C" fn(*mut c_void, IOReturn, *mut c_void, u32, u32, *mut u8, CFIndex);
type RemovalCallback = extern "C" fn(*mut c_void, IOReturn, *mut c_void);

const UTF8: u32 = 0x0800_0100; // kCFStringEncodingUTF8
const SINT32: CFIndex = 3; // kCFNumberSInt32Type
const REPORT_OUTPUT: u32 = 1; // kIOHIDReportTypeOutput
const OPTIONS_NONE: u32 = 0; // kIOHIDOptionsTypeNone (never Seize: it would lock the Mac keyboard)
const HIDPP_PAGES: [u16; 2] = [0xFF00, 0xFF43];
const INPUT_BUF: usize = 64;

#[cfg_attr(target_os = "macos", link(name = "CoreFoundation", kind = "framework"))]
extern "C" {
    static kCFRunLoopDefaultMode: CFStringRef;
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;
    fn CFNumberGetTypeID() -> CFTypeID;
    fn CFStringGetTypeID() -> CFTypeID;
    fn CFNumberGetValue(number: CFTypeRef, kind: CFIndex, out: *mut c_void) -> u8;
    fn CFStringCreateWithCString(alloc: CFTypeRef, s: *const c_char, enc: u32) -> CFStringRef;
    fn CFStringGetCString(s: CFStringRef, buf: *mut c_char, size: CFIndex, enc: u32) -> u8;
    fn CFSetGetCount(set: CFSetRef) -> CFIndex;
    fn CFSetGetValues(set: CFSetRef, values: *mut CFTypeRef);
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopRunInMode(mode: CFStringRef, seconds: f64, after_source: u8) -> i32;
}

#[cfg_attr(target_os = "macos", link(name = "IOKit", kind = "framework"))]
extern "C" {
    fn IOHIDManagerCreate(alloc: CFTypeRef, options: u32) -> IOHIDManagerRef;
    fn IOHIDManagerSetDeviceMatching(manager: IOHIDManagerRef, matching: CFTypeRef);
    fn IOHIDManagerCopyDevices(manager: IOHIDManagerRef) -> CFSetRef;
    fn IOHIDDeviceGetProperty(device: IOHIDDeviceRef, key: CFStringRef) -> CFTypeRef;
    fn IOHIDDeviceOpen(device: IOHIDDeviceRef, options: u32) -> IOReturn;
    fn IOHIDDeviceClose(device: IOHIDDeviceRef, options: u32) -> IOReturn;
    fn IOHIDDeviceSetReport(
        device: IOHIDDeviceRef,
        kind: u32,
        report_id: CFIndex,
        report: *const u8,
        len: CFIndex,
    ) -> IOReturn;
    fn IOHIDDeviceRegisterInputReportCallback(
        device: IOHIDDeviceRef,
        report: *mut u8,
        len: CFIndex,
        callback: Option<ReportCallback>,
        context: *mut c_void,
    );
    fn IOHIDDeviceRegisterRemovalCallback(
        device: IOHIDDeviceRef,
        callback: Option<RemovalCallback>,
        context: *mut c_void,
    );
    fn IOHIDDeviceScheduleWithRunLoop(device: IOHIDDeviceRef, rl: CFRunLoopRef, mode: CFStringRef);
    fn IOHIDDeviceUnscheduleFromRunLoop(
        device: IOHIDDeviceRef,
        rl: CFRunLoopRef,
        mode: CFStringRef,
    );
}

/// Reads a numeric device property.
fn prop_i32(dev: IOHIDDeviceRef, key: &str) -> Option<i32> {
    let ckey = CString::new(key).ok()?;
    // SAFETY: `ckey` is a valid C string; the created CFString is released below;
    // the returned property follows the Get rule (not ours, do not release).
    unsafe {
        let k = CFStringCreateWithCString(std::ptr::null(), ckey.as_ptr(), UTF8);
        if k.is_null() {
            return None;
        }
        let v = IOHIDDeviceGetProperty(dev, k);
        CFRelease(k);
        if v.is_null() || CFGetTypeID(v) != CFNumberGetTypeID() {
            return None;
        }
        let mut out: i32 = 0;
        (CFNumberGetValue(v, SINT32, (&mut out as *mut i32).cast()) != 0).then_some(out)
    }
}

fn prop_string(dev: IOHIDDeviceRef, key: &str) -> String {
    let Ok(ckey) = CString::new(key) else {
        return String::new();
    };
    let mut buf = [0 as c_char; 256];
    // SAFETY: as in `prop_i32`; `buf` has the size given to CF.
    unsafe {
        let k = CFStringCreateWithCString(std::ptr::null(), ckey.as_ptr(), UTF8);
        if k.is_null() {
            return String::new();
        }
        let v = IOHIDDeviceGetProperty(dev, k);
        CFRelease(k);
        if v.is_null() || CFGetTypeID(v) != CFStringGetTypeID() {
            return String::new();
        }
        if CFStringGetCString(v, buf.as_mut_ptr(), buf.len() as CFIndex, UTF8) == 0 {
            return String::new();
        }
        std::ffi::CStr::from_ptr(buf.as_ptr())
            .to_string_lossy()
            .into_owned()
    }
}

fn u16_prop(dev: IOHIDDeviceRef, key: &str) -> Option<u16> {
    u16::try_from(prop_i32(dev, key)?).ok()
}

/// Retained device (CFRetain) + described node.
struct Found {
    dev: IOHIDDeviceRef,
    node: HidNode,
}

impl Drop for Found {
    fn drop(&mut self) {
        // SAFETY: `dev` foi retido em `enumerate`.
        unsafe { CFRelease(self.dev as CFTypeRef) }
    }
}

fn describe(dev: IOHIDDeviceRef) -> Option<HidNode> {
    let transport = prop_string(dev, "Transport");
    let bus = if transport.starts_with("Bluetooth") {
        BUS_BLUETOOTH
    } else {
        BUS_USB
    };
    let id = HidId {
        bus,
        vendor: u16_prop(dev, "VendorID")?,
        product: u16_prop(dev, "ProductID")?,
    };
    let role = classify(&id, false)?;
    let page = u16_prop(dev, "PrimaryUsagePage").unwrap_or(0);
    let usage = u16_prop(dev, "PrimaryUsage").unwrap_or(0);
    let location = prop_i32(dev, "LocationID").unwrap_or(0) as u32;
    Some(HidNode {
        node: format!("iohid-{location:08x}-{page:04x}-{usage:04x}"),
        path: iohid_path(location, page, usage),
        id,
        name: prop_string(dev, "Product"),
        phys: transport,
        uniq: prop_string(dev, "SerialNumber"),
        interface: None,
        hidpp: HIDPP_PAGES.contains(&page),
        role,
    })
}

/// Enumerates through IOHIDManager without opening any device.
fn enumerate() -> Result<Vec<Found>, DiscoveryError> {
    // SAFETY: manager and set follow the Create/Copy rule and are released here;
    // each stored device gets its own CFRetain before the set goes away.
    unsafe {
        let mgr = IOHIDManagerCreate(std::ptr::null(), 0);
        if mgr.is_null() {
            return Err(DiscoveryError::Io("IOHIDManagerCreate failed".into()));
        }
        IOHIDManagerSetDeviceMatching(mgr, std::ptr::null());
        let set = IOHIDManagerCopyDevices(mgr);
        let mut out = Vec::new();
        if !set.is_null() {
            let n = usize::try_from(CFSetGetCount(set)).unwrap_or(0);
            let mut devs: Vec<CFTypeRef> = vec![std::ptr::null(); n];
            CFSetGetValues(set, devs.as_mut_ptr());
            for d in devs {
                let dev = d as IOHIDDeviceRef;
                if let Some(node) = describe(dev) {
                    CFRetain(d);
                    out.push(Found { dev, node });
                }
            }
            CFRelease(set);
        }
        CFRelease(mgr as CFTypeRef);
        out.sort_by(|a, b| a.node.node.cmp(&b.node.node));
        Ok(out)
    }
}

#[derive(Default)]
struct Inbox {
    reports: VecDeque<Vec<u8>>,
    removed: bool,
}

extern "C" fn on_report(
    ctx: *mut c_void,
    result: IOReturn,
    _sender: *mut c_void,
    _kind: u32,
    _report_id: u32,
    report: *mut u8,
    len: CFIndex,
) {
    if ctx.is_null() || report.is_null() || result != 0 {
        return;
    }
    let Ok(len) = usize::try_from(len) else {
        return;
    };
    // SAFETY: `ctx` is the live Box<Inbox> of the handle (unregistered in Drop before
    // releasing); IOKit guarantees `len` valid bytes in `report`.
    unsafe {
        let inbox = &mut *ctx.cast::<Inbox>();
        let data = std::slice::from_raw_parts(report, len.min(INPUT_BUF));
        if inbox.reports.len() < 256 {
            inbox.reports.push_back(data.to_vec());
        }
    }
}

extern "C" fn on_removed(ctx: *mut c_void, _result: IOReturn, _sender: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    // SAFETY: idem `on_report`.
    unsafe { (*ctx.cast::<Inbox>()).removed = true }
}

pub struct MacHidHandle {
    dev: IOHIDDeviceRef,
    run_loop: CFRunLoopRef,
    inbox: *mut Inbox,
    buf: *mut [u8; INPUT_BUF],
}

impl RawReport for MacHidHandle {
    fn write_report(&mut self, report: &[u8]) -> Result<(), IoFault> {
        let Some(&id) = report.first() else {
            return Err(IoFault::Refused {
                reason: "empty report".into(),
            });
        };
        // SAFETY: `dev` is open and retained; the buffer lives during the synchronous call.
        let r = unsafe {
            IOHIDDeviceSetReport(
                self.dev,
                REPORT_OUTPUT,
                CFIndex::from(id),
                report.as_ptr(),
                report.len() as CFIndex,
            )
        };
        if r == 0 {
            Ok(())
        } else {
            Err(io_ioreturn(r))
        }
    }

    fn read_report(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, IoFault> {
        let deadline = Instant::now() + timeout;
        loop {
            // SAFETY: `inbox` is our Box; callbacks only run inside
            // CFRunLoopRunInMode on this same thread, never in parallel.
            let inbox = unsafe { &mut *self.inbox };
            if let Some(r) = inbox.reports.pop_front() {
                return Ok(Some(r));
            }
            if inbox.removed {
                return Err(IoFault::Disconnected);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            // SAFETY: default mode of the current run loop; returns after one source
            // or at the end of `left`.
            unsafe {
                CFRunLoopRunInMode(kCFRunLoopDefaultMode, left.as_secs_f64().min(0.05), 1);
            }
        }
    }
}

impl Drop for MacHidHandle {
    fn drop(&mut self) {
        // SAFETY: undoes exactly what `open` did, in reverse order, before
        // releasing the context and the buffer that the callbacks reference.
        unsafe {
            IOHIDDeviceRegisterInputReportCallback(
                self.dev,
                (*self.buf).as_mut_ptr(),
                INPUT_BUF as CFIndex,
                None,
                std::ptr::null_mut(),
            );
            IOHIDDeviceRegisterRemovalCallback(self.dev, None, std::ptr::null_mut());
            IOHIDDeviceUnscheduleFromRunLoop(self.dev, self.run_loop, kCFRunLoopDefaultMode);
            IOHIDDeviceClose(self.dev, OPTIONS_NONE);
            CFRelease(self.dev as CFTypeRef);
            drop(Box::from_raw(self.inbox));
            drop(Box::from_raw(self.buf));
        }
    }
}

pub struct IoHidBackend;

impl DeviceBackend for IoHidBackend {
    type Handle = MacHidHandle;

    fn list(&self) -> Result<Vec<HidNode>, DiscoveryError> {
        Ok(enumerate()?.into_iter().map(|f| f.node.clone()).collect())
    }

    fn open(&self, approved: &Approved) -> Result<MacHidHandle, OpenError> {
        let found = enumerate().map_err(|e| OpenError::NotApproved {
            reason: format!("discovery failed: {e:?}"),
        })?;
        let nodes: Vec<HidNode> = found.iter().map(|f| f.node.clone()).collect();
        let node = authorize(&nodes, approved)?;
        let f = found
            .iter()
            .find(|f| f.node.path == node.path)
            .ok_or(OpenError::NotFound)?;
        // SAFETY: `f.dev` is retained by `Found`; we retain it again for the handle.
        // Context and buffer are leaked Boxes returned in the handle's Drop.
        unsafe {
            let r = IOHIDDeviceOpen(f.dev, OPTIONS_NONE);
            if r != 0 {
                return Err(open_ioreturn(r));
            }
            CFRetain(f.dev as CFTypeRef);
            let inbox = Box::into_raw(Box::<Inbox>::default());
            let buf = Box::into_raw(Box::new([0u8; INPUT_BUF]));
            let run_loop = CFRunLoopGetCurrent();
            IOHIDDeviceRegisterInputReportCallback(
                f.dev,
                (*buf).as_mut_ptr(),
                INPUT_BUF as CFIndex,
                Some(on_report),
                inbox.cast(),
            );
            IOHIDDeviceRegisterRemovalCallback(f.dev, Some(on_removed), inbox.cast());
            IOHIDDeviceScheduleWithRunLoop(f.dev, run_loop, kCFRunLoopDefaultMode);
            Ok(MacHidHandle {
                dev: f.dev,
                run_loop,
                inbox,
                buf,
            })
        }
    }
}
