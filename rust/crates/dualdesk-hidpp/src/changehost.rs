//! Feature 0x1814 ChangeHost and IRoot getFeature (0x0000).
//!
//! Numbering: the Easy-Switch channel printed on the keyboard/mouse is 1..=3; the HID++
//! host index is 0..=2. Solaar shows "Host N" 0-based in HOSTS INFO and accepts
//! 1-based `change-host`; here the conversion is explicit in [`Channel`].

use crate::frame::{CodecError, Frame, ReportKind};
use serde::Serialize;

pub const FEATURE_ROOT_INDEX: u8 = 0x00;
pub const FEATURE_CHANGE_HOST: u16 = 0x1814;
pub const FN_GET_HOST_INFO: u8 = 0;
pub const FN_SET_CURRENT_HOST: u8 = 1;
pub const MAX_CHANNELS: u8 = 3;

/// Canal Easy-Switch 1-based (1..=3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Channel(u8);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeHostError {
    BadChannel(u8),
    BadSlot(u8),
    BadHostInfo(Vec<u8>),
    Codec(CodecError),
}

impl Channel {
    pub fn new(n: u8) -> Result<Channel, ChangeHostError> {
        if (1..=MAX_CHANNELS).contains(&n) {
            Ok(Channel(n))
        } else {
            Err(ChangeHostError::BadChannel(n))
        }
    }
    pub fn from_host_index(i: u8) -> Result<Channel, ChangeHostError> {
        Channel::new(i.checked_add(1).ok_or(ChangeHostError::BadChannel(i))?)
    }
    pub fn get(self) -> u8 {
        self.0
    }
    pub fn host_index(self) -> u8 {
        self.0 - 1
    }
}

impl From<CodecError> for ChangeHostError {
    fn from(e: CodecError) -> Self {
        ChangeHostError::Codec(e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Link {
    /// Device paired to a receiver (slot 1..=6), short frames when they fit.
    Receiver { slot: u8 },
    /// Direct Bluetooth: device 0xFF, long frames only.
    Bluetooth,
}

impl Link {
    pub fn device(self) -> Result<u8, ChangeHostError> {
        match self {
            Link::Receiver { slot } if (1..=6).contains(&slot) => Ok(slot),
            Link::Receiver { slot } => Err(ChangeHostError::BadSlot(slot)),
            Link::Bluetooth => Ok(0xFF),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FeatureInfo {
    pub index: u8,
    pub flags: u8,
    pub version: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HostInfo {
    pub count: u8,
    pub current: u8,
}

fn kind_for(link: Link, params: usize) -> ReportKind {
    match link {
        Link::Receiver { .. } if params <= crate::frame::SHORT_PARAMS => ReportKind::Short,
        _ => ReportKind::Long,
    }
}

fn build(
    link: Link,
    index: u8,
    function: u8,
    swid: u8,
    params: &[u8],
) -> Result<Frame, ChangeHostError> {
    let kind = kind_for(link, params.len());
    Ok(Frame::request(
        kind,
        link.device()?,
        index,
        function,
        swid,
        params,
    )?)
}

pub fn get_feature(link: Link, swid: u8, feature: u16) -> Result<Frame, ChangeHostError> {
    build(link, FEATURE_ROOT_INDEX, 0, swid, &feature.to_be_bytes())
}

/// `[index, type, version]`; index 0 = feature absent.
pub fn parse_feature_reply(params: &[u8]) -> Option<FeatureInfo> {
    match params {
        [index, flags, version, ..] if *index != 0 => Some(FeatureInfo {
            index: *index,
            flags: *flags,
            version: *version,
        }),
        _ => None,
    }
}

pub fn get_host_info(link: Link, index: u8, swid: u8) -> Result<Frame, ChangeHostError> {
    build(link, index, FN_GET_HOST_INFO, swid, &[])
}

/// fn0 -> `[count, current]`, current 0-based. Outside 1..=3 or incoherent = refusal.
pub fn parse_host_info(params: &[u8]) -> Result<HostInfo, ChangeHostError> {
    match params {
        [count, current, ..] if (1..=MAX_CHANNELS).contains(count) && current < count => {
            Ok(HostInfo {
                count: *count,
                current: *current,
            })
        }
        _ => Err(ChangeHostError::BadHostInfo(params.to_vec())),
    }
}

/// fn1 `[host_index]`. The device does not answer; the link drops if the switch happens.
pub fn set_current_host(
    link: Link,
    index: u8,
    swid: u8,
    channel: Channel,
) -> Result<Frame, ChangeHostError> {
    build(
        link,
        index,
        FN_SET_CURRENT_HOST,
        swid,
        &[channel.host_index()],
    )
}
