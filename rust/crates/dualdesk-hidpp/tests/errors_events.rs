use dualdesk_hidpp::error::{classify, Hidpp10Error, Hidpp20Error, ReplyClass};
use dualdesk_hidpp::event::{parse_event, Event};
use dualdesk_hidpp::frame::{Frame, ReportKind};

fn req() -> Frame {
    Frame::request(ReportKind::Short, 0x02, 0x0C, 1, 0x0A, &[0x01]).unwrap()
}

#[test]
fn hidpp20_error_codes_have_stable_names() {
    let table = [
        (0x00, "no-error"),
        (0x01, "unknown"),
        (0x02, "invalid-argument"),
        (0x03, "out-of-range"),
        (0x04, "hardware-error"),
        (0x05, "logitech-internal"),
        (0x06, "invalid-feature-index"),
        (0x07, "invalid-function"),
        (0x08, "busy"),
        (0x09, "unsupported"),
    ];
    for (code, name) in table {
        assert_eq!(Hidpp20Error::from_code(code).name(), name, "code {code:#x}");
    }
    assert_eq!(Hidpp20Error::from_code(0x42).name(), "unlisted");
}

#[test]
fn hidpp10_error_codes_have_stable_names() {
    let table = [
        (0x01, "invalid-sub-id"),
        (0x02, "invalid-address"),
        (0x03, "invalid-value"),
        (0x04, "connection-request-failed"),
        (0x05, "too-many-devices"),
        (0x06, "already-exists"),
        (0x07, "busy"),
        (0x08, "unknown-device"),
        (0x09, "resource-error"),
        (0x0A, "request-unavailable"),
        (0x0B, "invalid-parameter-value"),
        (0x0C, "wrong-pin-code"),
    ];
    for (code, name) in table {
        assert_eq!(Hidpp10Error::from_code(code).name(), name, "code {code:#x}");
    }
}

#[test]
fn matching_reply_returns_params() {
    let reply = Frame::decode(&[0x10, 0x02, 0x0C, 0x1A, 0x03, 0x01, 0x00]).unwrap();
    assert_eq!(
        classify(&req(), &reply),
        ReplyClass::Ok(vec![0x03, 0x01, 0x00])
    );
}

#[test]
fn short_8f_reply_means_device_unreachable() {
    let reply = Frame::decode(&[0x10, 0x02, 0x8F, 0x0C, 0x1A, 0x09, 0x00]).unwrap();
    assert_eq!(
        classify(&req(), &reply),
        ReplyClass::Unreachable(Hidpp10Error::from_code(0x09))
    );
}

#[test]
fn long_ff_reply_is_device_error_for_same_request_only() {
    let mut raw = vec![0x11, 0x02, 0xFF, 0x0C, 0x1A, 0x02];
    raw.resize(20, 0);
    let reply = Frame::decode(&raw).unwrap();
    assert_eq!(
        classify(&req(), &reply),
        ReplyClass::DeviceError(Hidpp20Error::from_code(0x02))
    );
    raw[4] = 0x1B; // outro swid: não é resposta a esta requisição
    let other = Frame::decode(&raw).unwrap();
    assert_eq!(classify(&req(), &other), ReplyClass::Unrelated);
}

#[test]
fn other_device_or_event_is_unrelated() {
    let other_dev = Frame::decode(&[0x10, 0x03, 0x0C, 0x1A, 0, 0, 0]).unwrap();
    assert_eq!(classify(&req(), &other_dev), ReplyClass::Unrelated);
    let event = Frame::decode(&[0x10, 0x02, 0x41, 0x10, 0x40, 0x67, 0xB3]).unwrap();
    assert_eq!(classify(&req(), &event), ReplyClass::Unrelated);
}

#[test]
fn connection_notification_reports_link_and_wpid() {
    let f = Frame::decode(&[0x10, 0x01, 0x41, 0x10, 0x40, 0x67, 0xB3]).unwrap();
    assert_eq!(
        parse_event(&f, None),
        Event::Connection {
            slot: 1,
            protocol: 0x10,
            link_established: false,
            wpid: 0xB367
        }
    );
    let f = Frame::decode(&[0x10, 0x03, 0x41, 0x10, 0x00, 0x42, 0xB0]).unwrap();
    assert!(matches!(
        parse_event(&f, None),
        Event::Connection {
            link_established: true,
            wpid: 0xB042,
            ..
        }
    ));
}

#[test]
fn change_host_event_only_with_swid_zero_on_known_index() {
    let mut raw = vec![0x11, 0x02, 0x0C, 0x00, 0x01];
    raw.resize(20, 0);
    let f = Frame::decode(&raw).unwrap();
    assert!(matches!(
        parse_event(&f, Some(0x0C)),
        Event::ChangeHost { slot: 2, .. }
    ));
    // índice desconhecido: não inventa significado
    assert!(matches!(parse_event(&f, None), Event::Other { .. }));
    // swid != 0 é resposta, não evento
    raw[3] = 0x0A;
    let f = Frame::decode(&raw).unwrap();
    assert!(matches!(parse_event(&f, Some(0x0C)), Event::Other { .. }));
}

#[test]
fn events_serialize_with_stable_type_tag() {
    let f = Frame::decode(&[0x10, 0x01, 0x41, 0x10, 0x40, 0x67, 0xB3]).unwrap();
    let v = serde_json::to_value(parse_event(&f, None)).unwrap();
    assert_eq!(v["type"], "connection");
    assert_eq!(v["link_established"], false);
    assert_eq!(v["wpid"], 0xB367);
}
