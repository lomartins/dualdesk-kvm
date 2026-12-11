//! Receptor + dispositivos HID++ simulados em memória, para testes.

use crate::frame::{Frame, ReportKind};
use crate::transport::{Transport, TransportError};
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeDevice {
    pub wpid: u16,
    /// Feature ids; o índice HID++ é a posição + 1 (0 é IRoot).
    pub features: Vec<u16>,
    pub host_count: u8,
    pub current_host: u8,
    pub online: bool,
    pub silent: bool,
    pub drop_link_on_switch: bool,
}

impl FakeDevice {
    pub fn new(wpid: u16, features: &[u16], host_count: u8, current_host: u8) -> Self {
        FakeDevice {
            wpid,
            features: features.to_vec(),
            host_count,
            current_host,
            online: true,
            silent: false,
            drop_link_on_switch: true,
        }
    }

    fn feature_at(&self, index: u8) -> Option<u16> {
        self.features
            .get(usize::from(index).checked_sub(1)?)
            .copied()
    }
}

#[derive(Debug, Default)]
pub struct FakeTransport {
    pub sent: Vec<Vec<u8>>,
    inbox: VecDeque<Vec<u8>>,
    devices: BTreeMap<u8, FakeDevice>,
}

impl FakeTransport {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_device(mut self, slot: u8, dev: FakeDevice) -> Self {
        self.devices.insert(slot, dev);
        self
    }
    pub fn device(&self, slot: u8) -> Option<&FakeDevice> {
        self.devices.get(&slot)
    }
    pub fn inject(&mut self, raw: Vec<u8>) {
        self.inbox.push_back(raw);
    }
}

fn reply(kind: ReportKind, device: u8, sub_id: u8, address: u8, params: &[u8]) -> Vec<u8> {
    Frame {
        kind,
        device,
        sub_id,
        address,
        params: params.to_vec(),
    }
    .encode()
    .unwrap_or_default()
}

impl Transport for FakeTransport {
    fn send(&mut self, report: &[u8]) -> Result<(), TransportError> {
        self.sent.push(report.to_vec());
        let f = Frame::decode(report).map_err(|e| TransportError::Io(format!("{e:?}")))?;
        let Some(dev) = self.devices.get_mut(&f.device) else {
            self.inbox.push_back(reply(
                ReportKind::Short,
                f.device,
                0x8F,
                f.sub_id,
                &[f.address, 0x08],
            ));
            return Ok(());
        };
        if !dev.online {
            self.inbox.push_back(reply(
                ReportKind::Short,
                f.device,
                0x8F,
                f.sub_id,
                &[f.address, 0x09],
            ));
            return Ok(());
        }
        if dev.silent {
            return Ok(());
        }
        let p = &f.params;
        if f.sub_id == 0 && f.function() == 0 {
            let wanted = u16::from_be_bytes([p[0], p[1]]);
            let index = dev
                .features
                .iter()
                .position(|x| *x == wanted)
                .map_or(0, |i| i as u8 + 1);
            self.inbox
                .push_back(reply(f.kind, f.device, 0, f.address, &[index, 0, 0]));
            return Ok(());
        }
        match (dev.feature_at(f.sub_id), f.function()) {
            (Some(0x1814), 0) => {
                let data = [dev.host_count, dev.current_host];
                self.inbox
                    .push_back(reply(f.kind, f.device, f.sub_id, f.address, &data));
            }
            (Some(0x1814), 1) => {
                let host = p[0];
                if host < dev.host_count && host != dev.current_host {
                    dev.current_host = host;
                    if dev.drop_link_on_switch {
                        dev.online = false;
                        let wpid = dev.wpid.to_le_bytes();
                        self.inbox.push_back(reply(
                            ReportKind::Short,
                            f.device,
                            0x41,
                            0x10,
                            &[0x40, wpid[0], wpid[1]],
                        ));
                    }
                }
            }
            _ => {
                let mut err = vec![0x11, f.device, 0xFF, f.sub_id, f.address, 0x06];
                err.resize(crate::frame::LONG_LEN, 0);
                self.inbox.push_back(err);
            }
        }
        Ok(())
    }

    fn recv(&mut self, _timeout_ms: u32) -> Result<Option<Vec<u8>>, TransportError> {
        Ok(self.inbox.pop_front())
    }
}
