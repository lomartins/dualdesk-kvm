//! `ReportTransport` (adaptador hidpp::Transport) contra dois dublês:
//! 1. um RawReport roteirizado em memória (falhas exatas de escrita/leitura);
//! 2. um socketpair SEQPACKET cujo outro lado é uma thread com o receptor
//!    falso do dualdesk-hidpp: exercita o caminho real poll/read/write do
//!    handle de /dev/hidraw sem nenhum dispositivo.
#![cfg(target_os = "linux")]

use dualdesk_hidpp::changehost::{Channel, Link};
use dualdesk_hidpp::fake::{FakeDevice, FakeTransport};
use dualdesk_hidpp::switch::{switch_host, SwitchError, SwitchOptions, SwitchStatus};
use dualdesk_hidpp::transport::{Transport, TransportError};
use dualdesk_transport::backend::RawReport;
use dualdesk_transport::error::IoFault;
use dualdesk_transport::hidraw::FdReport;
use dualdesk_transport::transport::{ReportTransport, MAX_WAIT_MS};
use rustix::net::{socketpair, AddressFamily, SocketFlags, SocketType};
use std::collections::VecDeque;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const FEATURES: [u16; 3] = [0x0001, 0x0003, 0x1814];
const GET_FEATURE: [u8; 7] = [0x10, 0x03, 0x00, 0x0A, 0x18, 0x14, 0x00];
const GET_HOST_INFO: [u8; 7] = [0x10, 0x03, 0x03, 0x0A, 0x00, 0x00, 0x00];
const SET_HOST_2: [u8; 7] = [0x10, 0x03, 0x03, 0x1A, 0x01, 0x00, 0x00];

fn opts() -> SwitchOptions {
    SwitchOptions {
        reply_timeout_ms: 150,
        departure_window_ms: 120,
        ..SwitchOptions::default()
    }
}

fn mouse() -> FakeDevice {
    FakeDevice::new(0xB042, &FEATURES, 3, 0)
}

// ---- dublê roteirizado --------------------------------------------------------

#[derive(Default)]
struct Scripted {
    reads: VecDeque<Result<Option<Vec<u8>>, IoFault>>,
    noise_forever: bool,
    writes: Vec<Vec<u8>>,
    fail_write_at: Option<(usize, IoFault)>,
    asked: Vec<Duration>,
}

impl RawReport for Scripted {
    fn write_report(&mut self, report: &[u8]) -> Result<(), IoFault> {
        if let Some((n, f)) = &self.fail_write_at {
            if self.writes.len() == *n {
                return Err(f.clone());
            }
        }
        self.writes.push(report.to_vec());
        Ok(())
    }
    fn read_report(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, IoFault> {
        self.asked.push(timeout);
        if self.noise_forever {
            return Ok(Some(vec![0x20; 15]));
        }
        self.reads.pop_front().unwrap_or(Ok(None))
    }
}

#[test]
fn non_hidpp_report_is_refused_before_any_write() {
    let mut t = ReportTransport::new(Scripted::default());
    for bad in [
        vec![0x20, 1, 2, 3],
        vec![0x10, 3, 0, 0x0A, 0],
        vec![0x11; 7],
        vec![],
    ] {
        assert!(
            matches!(t.send(&bad), Err(TransportError::Io(ref m)) if m.contains("refused")),
            "{bad:?}"
        );
    }
    assert!(t.into_inner().writes.is_empty());
}

#[test]
fn recv_never_waits_longer_than_the_cap() {
    let mut t = ReportTransport::new(Scripted::default());
    assert_eq!(t.recv(u32::MAX).unwrap(), None);
    let h = t.into_inner();
    assert!(!h.asked.is_empty());
    assert!(h
        .asked
        .iter()
        .all(|d| *d <= Duration::from_millis(u64::from(MAX_WAIT_MS))));
}

#[test]
fn dj_noise_is_dropped_and_counted_and_bounded() {
    let mut s = Scripted::default();
    s.reads.push_back(Ok(Some(vec![0x20; 15])));
    s.reads.push_back(Ok(Some(vec![0x21; 32])));
    s.reads.push_back(Ok(Some(GET_FEATURE.to_vec())));
    let mut t = ReportTransport::new(s);
    assert_eq!(t.recv(100).unwrap(), Some(GET_FEATURE.to_vec()));
    assert_eq!(t.stats().dropped_non_hidpp, 2);
    assert_eq!(t.stats().received, 1);

    let mut t = ReportTransport::new(Scripted {
        noise_forever: true,
        ..Scripted::default()
    });
    let start = Instant::now();
    assert_eq!(
        t.recv(100).unwrap(),
        None,
        "ruído infinito não prende o chamador"
    );
    assert!(start.elapsed() < Duration::from_millis(500));
}

#[test]
fn disconnect_on_the_change_host_write_is_a_transport_error() {
    let mut s = Scripted {
        fail_write_at: Some((2, IoFault::Disconnected)),
        ..Scripted::default()
    };
    s.reads
        .push_back(Ok(Some(vec![0x10, 3, 0x00, 0x0A, 0x03, 0x00, 0x00])));
    s.reads
        .push_back(Ok(Some(vec![0x10, 3, 0x03, 0x0A, 0x03, 0x00, 0x00])));
    let mut t = ReportTransport::new(s);
    let r = switch_host(
        &mut t,
        Link::Receiver { slot: 3 },
        Channel::new(2).unwrap(),
        &opts(),
    );
    assert!(
        matches!(r, Err(SwitchError::Transport { ref detail }) if detail.contains("Closed")),
        "{r:?}"
    );
    assert_eq!(t.into_inner().writes, [GET_FEATURE, GET_HOST_INFO]);
}

#[test]
fn read_disconnect_maps_to_closed() {
    let mut s = Scripted::default();
    s.reads.push_back(Err(IoFault::Disconnected));
    let mut t = ReportTransport::new(s);
    assert_eq!(t.recv(100), Err(TransportError::Closed));
}

// ---- socketpair + receptor falso numa thread -------------------------------------

#[derive(Default, Clone)]
struct DeviceScript {
    /// Quadro injetado antes de cada resposta (ex.: resposta de outro cliente).
    before_reply: Option<Vec<u8>>,
    /// Fecha o lado do dispositivo depois de N requisições.
    close_after: Option<usize>,
}

fn spawn_receiver(
    fake: FakeTransport,
    script: DeviceScript,
) -> (FdReport, JoinHandle<Vec<Vec<u8>>>) {
    let (host, dev) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    let join = std::thread::spawn(move || {
        let mut fake = fake;
        let mut dev = FdReport::from_fd(dev).unwrap();
        let mut seen = Vec::new();
        loop {
            match dev.read_report(Duration::from_millis(50)) {
                Ok(Some(req)) => {
                    seen.push(req.clone());
                    if let Some(f) = &script.before_reply {
                        dev.write_report(f).unwrap();
                    }
                    fake.send(&req).unwrap();
                    while let Some(reply) = fake.recv(0).unwrap() {
                        dev.write_report(&reply).unwrap();
                    }
                    if script.close_after == Some(seen.len()) {
                        return seen;
                    }
                }
                Ok(None) => continue,
                Err(_) => return seen,
            }
        }
    });
    (FdReport::from_fd(host).unwrap(), join)
}

#[test]
fn switch_over_socketpair_sends_three_exact_frames_and_sees_departure() {
    let (h, join) = spawn_receiver(
        FakeTransport::new().with_device(3, mouse()),
        DeviceScript::default(),
    );
    let mut t = ReportTransport::new(h);
    let r = switch_host(
        &mut t,
        Link::Receiver { slot: 3 },
        Channel::new(2).unwrap(),
        &opts(),
    )
    .unwrap();
    assert_eq!(r.status, SwitchStatus::Requested);
    assert_eq!(r.arrival, "unverified");
    assert!(r.departure_observed);
    assert_eq!(t.stats().sent, 3);
    drop(t);
    assert_eq!(
        join.join().unwrap(),
        [GET_FEATURE, GET_HOST_INFO, SET_HOST_2]
    );
}

#[test]
fn foreign_sw_id_reply_is_ignored_and_flagged() {
    // outro cliente HID++ (ex.: Solaar) com sw_id 0x0F, mesma feature e função
    let foreign = vec![0x10, 3, 0x00, 0x0F, 0x07, 0x00, 0x00];
    let (h, join) = spawn_receiver(
        FakeTransport::new().with_device(3, mouse()),
        DeviceScript {
            before_reply: Some(foreign),
            ..DeviceScript::default()
        },
    );
    let mut t = ReportTransport::new(h);
    let r = switch_host(
        &mut t,
        Link::Receiver { slot: 3 },
        Channel::new(2).unwrap(),
        &opts(),
    )
    .unwrap();
    assert_eq!(
        r.feature_index, 3,
        "índice 7 da resposta alheia não foi usado"
    );
    assert!(t.stats().foreign_replies >= 1);
    drop(t);
    join.join().unwrap();
}

#[test]
fn no_reply_after_change_host_is_still_only_a_request() {
    let mut dev = mouse();
    dev.drop_link_on_switch = false;
    let (h, join) = spawn_receiver(
        FakeTransport::new().with_device(3, dev),
        DeviceScript::default(),
    );
    let mut t = ReportTransport::new(h);
    let start = Instant::now();
    let r = switch_host(
        &mut t,
        Link::Receiver { slot: 3 },
        Channel::new(2).unwrap(),
        &opts(),
    )
    .unwrap();
    assert_eq!(r.status, SwitchStatus::Requested);
    assert!(!r.departure_observed);
    assert!(start.elapsed() < Duration::from_secs(2));
    drop(t);
    assert_eq!(join.join().unwrap().len(), 3);
}

#[test]
fn missing_reply_times_out_at_get_feature_with_one_frame() {
    let mut dev = mouse();
    dev.silent = true;
    let (h, join) = spawn_receiver(
        FakeTransport::new().with_device(3, dev),
        DeviceScript::default(),
    );
    let mut t = ReportTransport::new(h);
    let r = switch_host(
        &mut t,
        Link::Receiver { slot: 3 },
        Channel::new(2).unwrap(),
        &opts(),
    );
    assert_eq!(
        r,
        Err(SwitchError::Timeout {
            stage: "get-feature"
        })
    );
    drop(t);
    assert_eq!(join.join().unwrap(), [GET_FEATURE]);
}

#[test]
fn device_vanishing_mid_session_is_closed_not_success() {
    let (h, join) = spawn_receiver(
        FakeTransport::new().with_device(3, mouse()),
        DeviceScript {
            close_after: Some(1),
            ..DeviceScript::default()
        },
    );
    let mut t = ReportTransport::new(h);
    let r = switch_host(
        &mut t,
        Link::Receiver { slot: 3 },
        Channel::new(2).unwrap(),
        &opts(),
    );
    assert!(
        matches!(r, Err(SwitchError::Transport { ref detail }) if detail.contains("Closed")),
        "{r:?}"
    );
    assert_eq!(join.join().unwrap(), [GET_FEATURE]);
}
