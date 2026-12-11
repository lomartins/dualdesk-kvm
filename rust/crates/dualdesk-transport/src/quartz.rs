//! Read-only macOS CoreGraphics display inventory for `probe-layout` (port of
//! dualdesk/quartz.py `online`). Only query functions are declared: no layout
//! mutator (`CGBeginDisplayConfiguration`, ...) is imported anywhere.
//!
//! PROOF STATE: the FFI block compiles on macOS only (CI `macos-latest`); on
//! Linux it is type-checked with `RUSTFLAGS="--cfg dualdesk_macos_check"`
//! (no link, never executed). The truncation/ordering rules live in the pure
//! [`inventory`] function and are unit-tested on every platform.

/// One online display, as CoreGraphics reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayRow {
    pub id: u32,
    pub builtin: bool,
    pub vendor: u32,
    pub model: u32,
    pub serial: u32,
    pub active: bool,
    pub asleep: bool,
    pub wide: u64,
    pub high: u64,
}

/// Size of the id buffer; a listing that fills it may be truncated and is refused.
pub const MAX_DISPLAYS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryError {
    /// The listing call failed, returned no display, or may be truncated.
    Unavailable,
}

impl std::fmt::Display for InventoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("online inventory unavailable or truncated")
    }
}

impl std::error::Error for InventoryError {}

/// Builds the sorted inventory. `list` fills the id buffer and returns
/// `(CGError, count)`; `query` reads one display's properties.
pub fn inventory(
    list: impl FnOnce(&mut [u32]) -> (i32, u32),
    query: impl Fn(u32) -> DisplayRow,
) -> Result<Vec<DisplayRow>, InventoryError> {
    let mut ids = [0u32; MAX_DISPLAYS];
    let (err, count) = list(&mut ids);
    let count = count as usize;
    if err != 0 || count == 0 || count >= MAX_DISPLAYS {
        return Err(InventoryError::Unavailable);
    }
    let mut rows: Vec<DisplayRow> = ids[..count].iter().map(|id| query(*id)).collect();
    rows.sort_by_key(|r| r.id);
    Ok(rows)
}

#[cfg(any(target_os = "macos", dualdesk_macos_check))]
#[allow(unsafe_code)]
mod ffi {
    use super::DisplayRow;

    #[cfg_attr(target_os = "macos", link(name = "CoreGraphics", kind = "framework"))]
    extern "C" {
        fn CGGetOnlineDisplayList(max: u32, ids: *mut u32, count: *mut u32) -> i32;
        fn CGDisplayIsBuiltin(id: u32) -> u32;
        fn CGDisplayVendorNumber(id: u32) -> u32;
        fn CGDisplayModelNumber(id: u32) -> u32;
        fn CGDisplaySerialNumber(id: u32) -> u32;
        fn CGDisplayIsActive(id: u32) -> u32;
        fn CGDisplayIsAsleep(id: u32) -> u32;
        fn CGDisplayPixelsWide(id: u32) -> usize;
        fn CGDisplayPixelsHigh(id: u32) -> usize;
    }

    pub fn list(ids: &mut [u32]) -> (i32, u32) {
        let mut count = 0u32;
        // SAFETY: `ids` is a valid writable buffer of `ids.len()` u32 and
        // `count` a valid out pointer; CoreGraphics writes at most `max` ids.
        let err = unsafe { CGGetOnlineDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
        (err, count)
    }

    pub fn query(id: u32) -> DisplayRow {
        // SAFETY: plain query functions taking a display id by value; an
        // unknown id yields zeros, never a fault.
        unsafe {
            DisplayRow {
                id,
                builtin: CGDisplayIsBuiltin(id) != 0,
                vendor: CGDisplayVendorNumber(id),
                model: CGDisplayModelNumber(id),
                serial: CGDisplaySerialNumber(id),
                active: CGDisplayIsActive(id) != 0,
                asleep: CGDisplayIsAsleep(id) != 0,
                wide: CGDisplayPixelsWide(id) as u64,
                high: CGDisplayPixelsHigh(id) as u64,
            }
        }
    }
}

/// Online displays through CoreGraphics (macOS only).
#[cfg(any(target_os = "macos", dualdesk_macos_check))]
pub fn online() -> Result<Vec<DisplayRow>, InventoryError> {
    inventory(ffi::list, ffi::query)
}
