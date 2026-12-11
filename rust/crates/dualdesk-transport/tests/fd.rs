//! `FdReport` (o handle de /dev/hidraw) exercitado em socketpair SEQPACKET
//! (preserva fronteira de relatório como o hidraw) e em pty. Nenhum hidraw real.
#![cfg(target_os = "linux")]

use dualdesk_transport::backend::RawReport;
use dualdesk_transport::error::IoFault;
use dualdesk_transport::hidraw::FdReport;
use rustix::fs::{fcntl_getfl, OFlags};
use rustix::net::{socketpair, AddressFamily, SocketFlags, SocketType};
use rustix::pty::{grantpt, openpt, ptsname, unlockpt, OpenptFlags};
use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};

fn pair() -> (FdReport, OwnedFd) {
    let (a, b) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    (FdReport::from_fd(a).unwrap(), b)
}

const SHORT: [u8; 7] = [0x10, 0x03, 0x00, 0x0A, 0x18, 0x14, 0x00];

#[test]
fn adopted_fd_is_non_blocking() {
    let (a, _b) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    let h = FdReport::from_fd(a).unwrap();
    drop(h);
    let (c, _d) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    assert!(!fcntl_getfl(&c).unwrap().contains(OFlags::NONBLOCK));
    let probe = rustix::io::dup(&c).unwrap();
    let _h = FdReport::from_fd(probe).unwrap();
    assert!(
        fcntl_getfl(&c).unwrap().contains(OFlags::NONBLOCK),
        "O_NONBLOCK vale para a descrição de arquivo compartilhada"
    );
}

#[test]
fn reports_keep_their_boundaries_both_ways() {
    let (mut h, peer) = pair();
    h.write_report(&SHORT).unwrap();
    let mut buf = [0u8; 64];
    let n = rustix::io::read(&peer, &mut buf).unwrap();
    assert_eq!(&buf[..n], &SHORT);
    let long = [0x11u8; 20];
    rustix::io::write(&peer, &SHORT).unwrap();
    rustix::io::write(&peer, &long).unwrap();
    let t = Duration::from_millis(200);
    assert_eq!(h.read_report(t).unwrap(), Some(SHORT.to_vec()));
    assert_eq!(h.read_report(t).unwrap(), Some(long.to_vec()));
}

#[test]
fn silent_peer_times_out_within_the_deadline() {
    let (mut h, _peer) = pair();
    let start = Instant::now();
    assert_eq!(h.read_report(Duration::from_millis(60)).unwrap(), None);
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(50), "{took:?}");
    assert!(took < Duration::from_millis(1000), "{took:?}");
    let start = Instant::now();
    assert_eq!(h.read_report(Duration::ZERO).unwrap(), None);
    assert!(start.elapsed() < Duration::from_millis(50));
}

#[test]
fn closed_peer_is_a_disconnect_on_read_and_write() {
    let (mut h, peer) = pair();
    drop(peer);
    assert_eq!(
        h.read_report(Duration::from_millis(100)),
        Err(IoFault::Disconnected)
    );
    assert_eq!(h.write_report(&SHORT), Err(IoFault::Disconnected));
}

#[test]
fn pty_hangup_behaves_like_hidraw_unplug() {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let name = ptsname(&master, Vec::new()).unwrap();
    let slave = rustix::fs::open(
        name.as_c_str(),
        OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .unwrap();
    let mut h = FdReport::from_fd(slave).unwrap();
    drop(master);
    let start = Instant::now();
    assert_eq!(
        h.read_report(Duration::from_millis(500)),
        Err(IoFault::Disconnected)
    );
    assert!(
        start.elapsed() < Duration::from_millis(400),
        "sem esperar o prazo"
    );
    assert_eq!(h.write_report(&SHORT), Err(IoFault::Disconnected));
}

#[test]
fn full_queue_returns_would_block_instead_of_blocking() {
    let (mut h, _peer) = pair();
    let start = Instant::now();
    let mut outcome = None;
    for _ in 0..1_000_000 {
        match h.write_report(&[0x11; 20]) {
            Ok(()) => continue,
            Err(e) => {
                outcome = Some(e);
                break;
            }
        }
    }
    assert_eq!(outcome, Some(IoFault::WouldBlock));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn empty_report_is_refused_without_writing() {
    let (mut h, peer) = pair();
    assert!(matches!(h.write_report(&[]), Err(IoFault::Refused { .. })));
    let mut buf = [0u8; 8];
    let mut fds = [rustix::event::PollFd::new(
        &peer,
        rustix::event::PollFlags::IN,
    )];
    let zero = rustix::event::Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    assert_eq!(rustix::event::poll(&mut fds, Some(&zero)).unwrap(), 0);
    let _ = &mut buf;
}
