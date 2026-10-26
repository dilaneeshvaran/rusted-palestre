use std::io::Cursor;

use palestre::env::ActionKind;
use palestre::fault::Fault;
use palestre::net::frame::{read_frame, write_frame, CLIENT_PAYLOAD_MAX};
use palestre::net::messages::*;
use palestre::vm::{ActionRecord, TurnResult, MEMORY_SIZE};
use serde_json::{json, Value};

#[test]
fn open_negotiates_transport_without_comparing_spec_versions() {
    let open: Open = parse(br#"{"proto":1,"client":"fixture","spec_version":"future"}"#).unwrap();
    assert_eq!(open.validate(), Ok(()));
    assert_eq!(
        serde_json::to_value(&open).unwrap(),
        json!({"proto":1,"client":"fixture"})
    );
    let open: Open = parse(br#"{"proto":1}"#).unwrap();
    assert_eq!(open.validate(), Ok(()));
    assert_eq!(serde_json::to_string(&open).unwrap(), r#"{"proto":1}"#);
}

#[test]
fn open_distinguishes_bad_json_fields_from_unsupported_protocols() {
    for fixture in [
        r#"{}"#,
        r#"{"proto":"1"}"#,
        r#"{"proto":null}"#,
        r#"{"proto":true}"#,
        r#"{"proto":1,"client":3}"#,
        r#"{"proto":1,"proto":2}"#,
    ] {
        assert!(matches!(
            parse::<Open>(fixture.as_bytes()),
            Err(ErrorCode::BadFrame)
        ));
    }
    for proto in ["0", "2", "-1", "1.0", "1.5", "65536"] {
        let fixture = format!("{{\"proto\":{proto}}}");
        let open: Open = parse(fixture.as_bytes()).unwrap();
        assert_eq!(open.validate(), Err(ErrorCode::BadProto));
    }
}

#[test]
fn ready_reports_spec_version_separately_from_proto() {
    for version in ["1.8.0", "1.8.1", "2.0.0"] {
        let bytes = serde_json::to_vec(&Ready {
            proto: 1,
            spec: "PBC1",
            spec_version: version,
            sessions_max: 16,
        })
        .unwrap();
        let ready: ReadyReply = parse(&bytes).unwrap();
        assert_eq!(ready.validate(), Ok(()));
        assert_eq!(ready.spec_version, version);
    }
    for fixture in [
        r#"{"proto":2,"spec":"PBC1","spec_version":"1.8.0","sessions_max":16}"#,
        r#"{"proto":1,"spec":"other","spec_version":"1.8.0","sessions_max":16}"#,
        r#"{"proto":1,"spec":"PBC1","spec_version":"","sessions_max":16}"#,
        r#"{"proto":1,"spec":"PBC1","spec_version":"1.8.0","sessions_max":0}"#,
    ] {
        assert!(parse::<ReadyReply>(fixture.as_bytes())
            .unwrap()
            .validate()
            .is_err());
    }
}

#[test]
fn session_ids_are_ascii_bounded_and_opaque() {
    for byte in 0..=127u8 {
        let id = char::from(byte).to_string();
        let expected = byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-';
        assert_eq!(valid_session(&id), expected, "byte {byte}");
    }
    assert!(valid_session(&"a".repeat(64)));
    for id in [
        "".to_string(),
        "a".repeat(65),
        "é".to_string(),
        "Ａ".to_string(),
    ] {
        assert!(!valid_session(&id));
    }
    let hash = "a".repeat(64);
    for id in ["001", "A_b-9", "a_b-9"] {
        let bytes = serde_json::to_vec(&Session {
            session: id,
            pbc_sha256: &hash,
            code_len: 1,
        })
        .unwrap();
        let session: SessionReply = parse(&bytes).unwrap();
        assert_eq!(session.validate(&hash), Ok(()));
        assert_eq!(session.session, id);
    }
    let fixture = format!(r#"{{"session":"\u0041_01","pbc_sha256":"{hash}","code_len":1}}"#);
    assert_eq!(
        parse::<SessionReply>(fixture.as_bytes()).unwrap().session,
        "A_01"
    );
}

#[test]
fn session_attestations_validate_hash_and_code_length() {
    let hash = "a".repeat(64);
    let mut session = SessionReply {
        session: "001".into(),
        pbc_sha256: hash.clone(),
        code_len: 1,
    };
    assert_eq!(session.validate(&hash), Ok(()));
    assert!(session.validate(&"b".repeat(64)).is_err());
    for length in [0, 65536] {
        session.code_len = length;
        assert!(session.validate(&hash).is_err());
    }
    session.code_len = 65535;
    assert_eq!(session.validate(&hash), Ok(()));
    session.session = "bad id".into();
    assert!(session.validate(&hash).is_err());
}

#[test]
fn exec_round_trip_keeps_memory_budget_and_session() {
    let mut memory = [0; MEMORY_SIZE];
    memory[0] = i64::MIN;
    memory[255] = i64::MAX;
    for budget in [1, 65535] {
        let bytes = serde_json::to_vec(&ExecRequest {
            session: "001-A",
            mem: &memory,
            budget,
        })
        .unwrap();
        let exec: Exec = parse(&bytes).unwrap();
        assert_eq!(exec.session, "001-A");
        assert_eq!(exec.validate(), Ok((memory, budget)));
    }
}

#[test]
fn exec_validates_memory_and_budget_at_the_request_boundary() {
    let mut fixture = json!({"session":"001","mem":vec![0;256],"budget":1});
    for length in [0, 255, 257] {
        fixture["mem"] = json!(vec![0; length]);
        let exec: Exec = parse(&serde_json::to_vec(&fixture).unwrap()).unwrap();
        assert_eq!(exec.validate(), Err(ErrorCode::BadMemory));
    }
    fixture["mem"] = json!(vec![0; 256]);
    for budget in [json!(0), json!(-1), json!(65536), json!(1.5), json!(1.0)] {
        fixture["budget"] = budget;
        let exec: Exec = parse(&serde_json::to_vec(&fixture).unwrap()).unwrap();
        assert_eq!(exec.validate(), Err(ErrorCode::BadBudget));
    }
    fixture["budget"] = json!(1);
    fixture["session"] = json!("bad id");
    let exec: Exec = parse(&serde_json::to_vec(&fixture).unwrap()).unwrap();
    assert_eq!(exec.validate(), Err(ErrorCode::BadFrame));
}

#[test]
fn callback_messages_preserve_action_names_and_i64_values() {
    let sense: Sense = parse(br#"{"k":13}"#).unwrap();
    assert_eq!(serde_json::to_string(&sense).unwrap(), r#"{"k":13}"#);
    let rand: Rand = parse(b"{}").unwrap();
    assert_eq!(serde_json::to_string(&rand).unwrap(), "{}");
    for (name, kind) in [
        ("MOVE", ActionKind::Move),
        ("TAKE", ActionKind::Take),
        ("DROP", ActionKind::Drop),
        ("EAT", ActionKind::Eat),
    ] {
        let bytes = serde_json::to_vec(&Act {
            kind: name,
            arg: i64::MIN,
        })
        .unwrap();
        let action: ActionRequest = parse(&bytes).unwrap();
        assert_eq!(action.validate(), Ok(kind));
        assert_eq!(action.arg, i64::MIN);
    }
    for name in ["move", "Take", "JUMP", ""] {
        assert!(ActionRequest {
            kind: name.into(),
            arg: 0
        }
        .validate()
        .is_err());
    }
    for value in [i64::MIN, -1, 0, i64::MAX] {
        let bytes = serde_json::to_vec(&ValueReply { value }).unwrap();
        for kind in [SENSED, DREW] {
            assert_eq!(parse_reply(kind, &bytes), Ok(Reply::Value(value)));
        }
    }
    for ok in [false, true] {
        let bytes = serde_json::to_vec(&ActedReply { ok }).unwrap();
        assert_eq!(parse_reply(ACTED, &bytes), Ok(Reply::Acted(ok)));
    }
}

#[test]
fn sensed_requires_exactly_one_value_or_runtime_fault() {
    for fixture in [
        r#"{}"#,
        r#"{"value":1,"fault":"BadSensor"}"#,
        r#"{"value":1,"fault":null}"#,
        r#"{"value":null}"#,
        r#"{"fault":"BadHeader"}"#,
        r#"{"fault":"badSensor"}"#,
        r#"{"value":1,"value":2}"#,
        r#"{"fault":"BadSensor","fault":"BadJump"}"#,
        r#"{"value":1.0}"#,
        r#"{"value":9223372036854775808}"#,
    ] {
        assert_eq!(
            parse_reply(SENSED, fixture.as_bytes()),
            Err(ErrorCode::BadFrame)
        );
    }
    assert_eq!(
        parse_reply(SENSED, br#"{"fault":"BadSensor"}"#),
        Ok(Reply::Fault(Fault::BadSensor))
    );
    assert_eq!(
        parse_reply(DREW, br#"{"fault":"BadSensor"}"#),
        Err(ErrorCode::BadFrame)
    );
    assert_eq!(parse_reply(ACTED, br#"{"ok":1}"#), Err(ErrorCode::BadFrame));
}

#[test]
fn fault_serialization_preserves_all_runtime_names() {
    for (fault, name) in [
        (Fault::BadConst, "BadConst"),
        (Fault::BadOpcode, "BadOpcode"),
        (Fault::Truncated, "Truncated"),
        (Fault::PcOutOfRange, "PcOutOfRange"),
        (Fault::BadJump, "BadJump"),
        (Fault::StackUnderflow, "StackUnderflow"),
        (Fault::StackOverflow, "StackOverflow"),
        (Fault::CallStackOverflow, "CallStackOverflow"),
        (Fault::CallStackUnderflow, "CallStackUnderflow"),
        (Fault::OutOfGas, "OutOfGas"),
        (Fault::DivByZero, "DivByZero"),
        (Fault::OutOfBounds, "OutOfBounds"),
        (Fault::BadSensor, "BadSensor"),
        (Fault::BadAction, "BadAction"),
        (Fault::AlreadyActed, "AlreadyActed"),
    ] {
        let bytes = serde_json::to_vec(&FaultReply {
            fault: fault.as_str(),
        })
        .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            json!({"fault":name})
        );
        assert_eq!(parse_reply(SENSED, &bytes), Ok(Reply::Fault(fault)));
        let result = TurnResult {
            mem: [0; 256],
            gas_used: 1,
            fault: Some(fault),
            act: None,
            trace: vec![],
        };
        let bytes = serde_json::to_vec(&ResultMessage::from(&result)).unwrap();
        assert_eq!(
            parse::<ResultReply>(&bytes).unwrap().validate(1),
            Ok(result)
        );
    }
}

#[test]
fn result_round_trip_preserves_memory_action_trace_and_null_fault() {
    for kind in [
        ActionKind::Move,
        ActionKind::Take,
        ActionKind::Drop,
        ActionKind::Eat,
    ] {
        let result = TurnResult {
            mem: [i64::MIN; 256],
            gas_used: 20,
            fault: None,
            act: Some(ActionRecord {
                kind,
                arg: i64::MAX,
                ok: false,
            }),
            trace: vec![i64::MIN, i64::MAX],
        };
        let bytes = serde_json::to_vec(&ResultMessage::from(&result)).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap()["fault"],
            Value::Null
        );
        assert_eq!(
            parse::<ResultReply>(&bytes).unwrap().validate(20),
            Ok(result)
        );
    }
}

#[test]
fn result_validation_rejects_invalid_memory_gas_faults_and_actions() {
    let base = json!({"mem":vec![0;256],"gas_used":1,"fault":null,"act":null,"trace":[]});
    for (field, value) in [
        ("mem", json!(vec![0; 255])),
        ("gas_used", json!(2)),
        ("trace", json!([1, 2])),
        ("fault", json!("BadHeader")),
        ("fault", json!("outofgas")),
        ("act", json!({"kind":"move","arg":0,"ok":true})),
    ] {
        let mut fixture = base.clone();
        fixture[field] = value;
        let result: ResultReply = parse(&serde_json::to_vec(&fixture).unwrap()).unwrap();
        assert!(result.validate(1).is_err());
    }
}

#[test]
fn error_codes_and_connection_policy_match_k8() {
    for (code, name, keeps_open) in [
        (ErrorCode::BadFrame, "bad_frame", false),
        (ErrorCode::BadProto, "bad_proto", false),
        (ErrorCode::BadProgram, "bad_program", false),
        (ErrorCode::TooManySessions, "too_many_sessions", true),
        (ErrorCode::NoSuchSession, "no_such_session", true),
        (ErrorCode::BadMemory, "bad_memory", false),
        (ErrorCode::BadBudget, "bad_budget", false),
        (ErrorCode::UnexpectedMessage, "unexpected_message", false),
    ] {
        let bytes = serde_json::to_vec(&ErrorMessage {
            code: code.as_str(),
            message: code.message(),
        })
        .unwrap();
        let reply: ErrorReply = parse(&bytes).unwrap();
        assert_eq!(reply.code, name);
        assert_eq!(reply.message, code.message());
        assert_eq!(code.keeps_open(), keeps_open);
    }
}

#[test]
fn submit_keeps_binary_pbc_bytes_on_the_wire() {
    let pbc = b"PBC1\x01\x00\x00\x00\x00\x00\x00\x01\x00";
    let mut wire = Vec::new();
    write_frame(&mut wire, SUBMIT, pbc, CLIENT_PAYLOAD_MAX).unwrap();
    assert_eq!(&wire[..5], &[0x13, 0, 0, 0, 13]);
    assert_eq!(&wire[5..], pbc);
    let mut payload = Vec::new();
    assert_eq!(
        read_frame(&mut Cursor::new(wire), &mut payload, CLIENT_PAYLOAD_MAX).unwrap(),
        Some(SUBMIT)
    );
    assert_eq!(payload, pbc);
    assert_eq!(validate_json(&payload), Err(ErrorCode::BadFrame));
}

#[test]
fn malformed_fields_are_rejected_before_semantic_validation() {
    for fixture in [
        r#"{"session":"a","mem":[],"budget":"1"}"#,
        r#"{"session":"a","mem":[1.5],"budget":1}"#,
        r#"{"session":"a","mem":[9223372036854775808],"budget":1}"#,
        r#"{"session":1,"mem":[],"budget":1}"#,
        r#"{"session":"a","budget":1}"#,
    ] {
        assert!(matches!(
            parse::<Exec>(fixture.as_bytes()),
            Err(ErrorCode::BadFrame)
        ));
    }
    for fixture in [r#"{}"#, r#"{"k":-1}"#, r#"{"k":256}"#, r#"{"k":"1"}"#] {
        assert!(matches!(
            parse::<Sense>(fixture.as_bytes()),
            Err(ErrorCode::BadFrame)
        ));
    }
    for fixture in [
        r#"{}"#,
        r#"{"kind":"MOVE"}"#,
        r#"{"kind":"MOVE","arg":null}"#,
    ] {
        assert!(matches!(
            parse::<ActionRequest>(fixture.as_bytes()),
            Err(ErrorCode::BadFrame)
        ));
    }
    for fixture in [b"{".as_slice(), b"{} {}", b"\xFF", b"{\"x\":01}"] {
        assert_eq!(validate_json(fixture), Err(ErrorCode::BadFrame));
    }
}

#[test]
fn response_parsing_rejects_missing_fields_and_wrong_types() {
    for fixture in [
        r#"{}"#,
        r#"{"proto":"1","spec":"PBC1","spec_version":"1.8.0","sessions_max":16}"#,
        r#"{"proto":1,"spec":"PBC1","spec_version":null,"sessions_max":16}"#,
    ] {
        assert!(parse::<ReadyReply>(fixture.as_bytes()).is_err());
    }
    for fixture in [
        r#"{}"#,
        r#"{"session":1,"pbc_sha256":"a","code_len":1}"#,
        r#"{"session":"a","pbc_sha256":"a","code_len":-1}"#,
    ] {
        assert!(parse::<SessionReply>(fixture.as_bytes()).is_err());
    }
    for fixture in [
        r#"{}"#,
        r#"{"code":1,"message":"error"}"#,
        r#"{"code":"bad_frame","message":null}"#,
    ] {
        assert!(parse::<ErrorReply>(fixture.as_bytes()).is_err());
    }
    for fixture in [
        r#"{}"#,
        r#"{"mem":[],"gas_used":65536,"fault":null,"act":null,"trace":[]}"#,
        r#"{"mem":[],"gas_used":0,"fault":3,"act":null,"trace":[]}"#,
        r#"{"mem":[],"gas_used":0,"fault":null,"act":{"kind":"MOVE","arg":0,"ok":1},"trace":[]}"#,
    ] {
        assert!(parse::<ResultReply>(fixture.as_bytes()).is_err());
    }
}
