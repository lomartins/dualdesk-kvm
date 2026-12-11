use dualdesk_hidpp::frame::{CodecError, Frame, ReportKind};

#[test]
fn short_frame_round_trips_with_zero_padding() {
    let f = Frame::request(ReportKind::Short, 0x03, 0x00, 0, 0x0A, &[0x18, 0x14]).unwrap();
    let raw = f.encode().unwrap();
    assert_eq!(raw, vec![0x10, 0x03, 0x00, 0x0A, 0x18, 0x14, 0x00]);
    let back = Frame::decode(&raw).unwrap();
    assert_eq!(back.kind, ReportKind::Short);
    assert_eq!(back.device, 0x03);
    assert_eq!(back.function(), 0);
    assert_eq!(back.swid(), 0x0A);
    assert_eq!(back.params, vec![0x18, 0x14, 0x00]);
}

#[test]
fn long_frame_is_twenty_bytes_and_keeps_function_and_swid() {
    let f = Frame::request(ReportKind::Long, 0xFF, 0x0C, 1, 0x0F, &[0x01]).unwrap();
    let raw = f.encode().unwrap();
    assert_eq!(raw.len(), 20);
    assert_eq!(&raw[..5], &[0x11, 0xFF, 0x0C, 0x1F, 0x01]);
    assert!(raw[5..].iter().all(|b| *b == 0));
    let back = Frame::decode(&raw).unwrap();
    assert_eq!((back.function(), back.swid()), (1, 0x0F));
    assert_eq!(back.params.len(), 16);
}

#[test]
fn decode_rejects_wrong_length_unknown_id_and_empty() {
    assert_eq!(Frame::decode(&[]), Err(CodecError::Empty));
    assert_eq!(
        Frame::decode(&[0x12, 1, 2, 3, 4, 5, 6]),
        Err(CodecError::UnknownReportId(0x12))
    );
    assert_eq!(
        Frame::decode(&[0x10, 1, 2, 3, 4, 5]),
        Err(CodecError::BadLength {
            kind: ReportKind::Short,
            expected: 7,
            got: 6
        })
    );
    let mut long = vec![0x11; 21];
    long[0] = 0x11;
    assert!(matches!(
        Frame::decode(&long),
        Err(CodecError::BadLength { expected: 20, .. })
    ));
}

#[test]
fn request_refuses_event_swid_bad_function_and_overflow() {
    assert_eq!(
        Frame::request(ReportKind::Short, 1, 2, 0, 0, &[]),
        Err(CodecError::BadSwid(0))
    );
    assert_eq!(
        Frame::request(ReportKind::Short, 1, 2, 16, 1, &[]),
        Err(CodecError::BadFunction(16))
    );
    assert_eq!(
        Frame::request(ReportKind::Short, 1, 2, 0, 1, &[0; 4]),
        Err(CodecError::TooManyParams {
            kind: ReportKind::Short,
            max: 3,
            got: 4
        })
    );
    assert!(Frame::request(ReportKind::Long, 1, 2, 0, 1, &[0; 17]).is_err());
}

#[test]
fn encode_refuses_hand_built_frame_with_too_many_params() {
    let f = Frame {
        kind: ReportKind::Short,
        device: 1,
        sub_id: 0x81,
        address: 0x00,
        params: vec![0; 5],
    };
    assert!(matches!(
        f.encode(),
        Err(CodecError::TooManyParams { max: 3, got: 5, .. })
    ));
}
