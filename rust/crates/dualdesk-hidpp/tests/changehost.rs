use dualdesk_hidpp::changehost::{
    get_feature, get_host_info, parse_feature_reply, parse_host_info, set_current_host, Channel,
    HostInfo, Link, FEATURE_CHANGE_HOST,
};
use dualdesk_hidpp::fake::{FakeDevice, FakeTransport};
use dualdesk_hidpp::switch::{switch_host, SwitchError, SwitchOptions, SwitchStatus};

const SLOT: u8 = 2;

fn link() -> Link {
    Link::Receiver { slot: SLOT }
}

fn mouse(current_host: u8) -> FakeDevice {
    // índices 1.. pela posição; 0x1814 fica no índice 3
    FakeDevice::new(0xB042, &[0x0001, 0x0003, 0x1814], 3, current_host)
}

fn opts() -> SwitchOptions {
    SwitchOptions::default()
}

#[test]
fn easy_switch_channel_is_one_based_and_host_index_zero_based() {
    assert_eq!(Channel::new(1).unwrap().host_index(), 0);
    assert_eq!(Channel::new(3).unwrap().host_index(), 2);
    assert_eq!(Channel::from_host_index(1).unwrap().get(), 2);
    for bad in [0u8, 4, 255] {
        assert!(Channel::new(bad).is_err(), "{bad}");
    }
    assert!(Channel::from_host_index(3).is_err());
}

#[test]
fn builders_emit_exact_bytes_for_receiver_and_bluetooth() {
    let raw = |f: dualdesk_hidpp::frame::Frame| f.encode().unwrap();
    assert_eq!(
        raw(get_feature(link(), 0x0A, FEATURE_CHANGE_HOST).unwrap()),
        vec![0x10, 0x02, 0x00, 0x0A, 0x18, 0x14, 0x00]
    );
    assert_eq!(
        raw(get_host_info(link(), 0x0C, 0x0A).unwrap()),
        vec![0x10, 0x02, 0x0C, 0x0A, 0x00, 0x00, 0x00]
    );
    let ch2 = Channel::new(2).unwrap();
    assert_eq!(
        raw(set_current_host(link(), 0x0C, 0x0A, ch2).unwrap()),
        vec![0x10, 0x02, 0x0C, 0x1A, 0x01, 0x00, 0x00]
    );
    let bt = raw(set_current_host(Link::Bluetooth, 0x0C, 0x0A, ch2).unwrap());
    assert_eq!(bt.len(), 20);
    assert_eq!(&bt[..5], &[0x11, 0xFF, 0x0C, 0x1A, 0x01]);
    assert!(Link::Receiver { slot: 0 }.device().is_err());
    assert!(Link::Receiver { slot: 7 }.device().is_err());
}

#[test]
fn feature_and_host_info_replies_are_validated() {
    assert_eq!(
        parse_feature_reply(&[0x0C, 0x00, 0x01]).unwrap().index,
        0x0C
    );
    assert!(parse_feature_reply(&[0x00, 0x00, 0x00]).is_none());
    assert!(parse_feature_reply(&[]).is_none());
    assert_eq!(
        parse_host_info(&[3, 1, 0]).unwrap(),
        HostInfo {
            count: 3,
            current: 1
        }
    );
    assert!(parse_host_info(&[0, 0]).is_err());
    assert!(parse_host_info(&[2, 2]).is_err());
    assert!(parse_host_info(&[5, 0]).is_err());
    assert!(parse_host_info(&[3]).is_err());
}

#[test]
fn switch_sends_lookup_read_and_one_change_host_without_claiming_arrival() {
    let mut t = FakeTransport::new().with_device(SLOT, mouse(0));
    let r = switch_host(&mut t, link(), Channel::new(2).unwrap(), &opts()).unwrap();
    assert_eq!(r.status, SwitchStatus::Requested);
    assert_eq!(r.arrival, "unverified");
    assert_eq!(r.feature_index, 3);
    assert_eq!((r.previous.get(), r.target.get(), r.host_count), (1, 2, 3));
    assert!(r.departure_observed, "fake drops the link after fn1");
    assert_eq!(t.sent.len(), 3);
    assert_eq!(t.sent[2], vec![0x10, 0x02, 0x03, 0x1A, 0x01, 0x00, 0x00]);
    assert_eq!(t.device(SLOT).unwrap().current_host, 1);
}

#[test]
fn departure_not_observed_is_still_only_a_request() {
    let mut dev = mouse(0);
    dev.drop_link_on_switch = false;
    let mut t = FakeTransport::new().with_device(SLOT, dev);
    let r = switch_host(&mut t, link(), Channel::new(3).unwrap(), &opts()).unwrap();
    assert_eq!(r.status, SwitchStatus::Requested);
    assert!(!r.departure_observed);
    assert_eq!(r.arrival, "unverified");
}

#[test]
fn already_on_target_sends_no_change_host() {
    let mut t = FakeTransport::new().with_device(SLOT, mouse(1));
    let r = switch_host(&mut t, link(), Channel::new(2).unwrap(), &opts()).unwrap();
    assert_eq!(r.status, SwitchStatus::AlreadyOnTarget);
    assert_eq!(t.sent.len(), 2);
}

#[test]
fn channel_beyond_host_count_is_refused_before_fn1() {
    let dev = FakeDevice::new(0xB042, &[0x1814], 2, 0);
    let mut t = FakeTransport::new().with_device(SLOT, dev);
    let e = switch_host(&mut t, link(), Channel::new(3).unwrap(), &opts()).unwrap_err();
    assert_eq!(
        e,
        SwitchError::OutOfRange {
            channel: 3,
            count: 2
        }
    );
    assert_eq!(t.sent.len(), 2);
}

#[test]
fn unreachable_device_stops_after_first_request() {
    let mut dev = mouse(0);
    dev.online = false;
    let mut t = FakeTransport::new().with_device(SLOT, dev);
    let e = switch_host(&mut t, link(), Channel::new(2).unwrap(), &opts()).unwrap_err();
    assert!(matches!(e, SwitchError::Unreachable { .. }), "{e:?}");
    assert_eq!(t.sent.len(), 1);
}

#[test]
fn missing_feature_is_unsupported() {
    let dev = FakeDevice::new(0xB042, &[0x0001], 3, 0);
    let mut t = FakeTransport::new().with_device(SLOT, dev);
    let e = switch_host(&mut t, link(), Channel::new(2).unwrap(), &opts()).unwrap_err();
    assert_eq!(e, SwitchError::Unsupported);
    assert_eq!(t.sent.len(), 1);
}

#[test]
fn silent_device_times_out_without_further_writes() {
    let mut dev = mouse(0);
    dev.silent = true;
    let mut t = FakeTransport::new().with_device(SLOT, dev);
    let e = switch_host(&mut t, link(), Channel::new(2).unwrap(), &opts()).unwrap_err();
    assert_eq!(
        e,
        SwitchError::Timeout {
            stage: "get-feature"
        }
    );
    assert_eq!(t.sent.len(), 1);
}

#[test]
fn unrelated_events_before_reply_are_skipped() {
    let mut t = FakeTransport::new().with_device(SLOT, mouse(0));
    t.inject(vec![0x10, 0x01, 0x41, 0x10, 0x00, 0x67, 0xB3]);
    let r = switch_host(&mut t, link(), Channel::new(2).unwrap(), &opts()).unwrap();
    assert_eq!(r.status, SwitchStatus::Requested);
}

#[test]
fn receipt_json_has_stable_fields() {
    let mut t = FakeTransport::new().with_device(SLOT, mouse(0));
    let r = switch_host(&mut t, link(), Channel::new(2).unwrap(), &opts()).unwrap();
    let v = serde_json::to_value(&r).unwrap();
    let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "arrival",
            "departure_observed",
            "feature_index",
            "host_count",
            "previous",
            "status",
            "target"
        ]
    );
    assert_eq!(v["status"], "requested");
    assert_eq!(v["previous"], 1);
    assert_eq!(v["target"], 2);
}

#[test]
fn crate_sources_never_touch_devices_files_or_network() {
    let sources = [
        include_str!("../src/lib.rs"),
        include_str!("../src/frame.rs"),
        include_str!("../src/error.rs"),
        include_str!("../src/event.rs"),
        include_str!("../src/changehost.rs"),
        include_str!("../src/transport.rs"),
        include_str!("../src/fake.rs"),
        include_str!("../src/switch.rs"),
    ];
    for src in sources {
        for banned in [
            "/dev/",
            "std::fs",
            "File::",
            "OpenOptions",
            "std::net",
            "std::process",
            "unsafe {",
            "unsafe fn",
        ] {
            assert!(!src.contains(banned), "found {banned}");
        }
    }
}
