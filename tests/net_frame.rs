use std::io::{self, Cursor, Read};

use palestre::net::frame::{
    read_frame, write_frame, FrameError, CLIENT_PAYLOAD_MAX, SERVER_PAYLOAD_MAX,
};
use palestre::net::messages::{ErrorCode, OPEN, SUBMIT};

struct ByteReader(Cursor<Vec<u8>>);

impl Read for ByteReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let length = buffer.len().min(1);
        self.0.read(&mut buffer[..length])
    }
}

#[test]
fn frames_handle_fragmented_and_concatenated_messages() -> io::Result<()> {
    let mut bytes = Vec::new();
    write_frame(&mut bytes, OPEN, b"{}", CLIENT_PAYLOAD_MAX)?;
    write_frame(&mut bytes, SUBMIT, &[0, 255, 13], CLIENT_PAYLOAD_MAX)?;
    assert_eq!(&bytes[..5], &[OPEN, 0, 0, 0, 2]);
    let mut reader = ByteReader(Cursor::new(bytes));
    let mut payload = Vec::new();
    assert!(matches!(
        read_frame(&mut reader, &mut payload, CLIENT_PAYLOAD_MAX),
        Ok(Some(OPEN))
    ));
    assert_eq!(payload, b"{}");
    assert!(matches!(
        read_frame(&mut reader, &mut payload, CLIENT_PAYLOAD_MAX),
        Ok(Some(SUBMIT))
    ));
    assert_eq!(payload, [0, 255, 13]);
    assert!(matches!(
        read_frame(&mut reader, &mut payload, CLIENT_PAYLOAD_MAX),
        Ok(None)
    ));
    Ok(())
}

#[test]
fn invalid_headers_are_rejected_without_allocating_or_reading_the_payload() {
    for (kind, length, limit) in [
        (OPEN, CLIENT_PAYLOAD_MAX + 1, CLIENT_PAYLOAD_MAX),
        (OPEN, SERVER_PAYLOAD_MAX + 1, SERVER_PAYLOAD_MAX),
        (0x10, 0, CLIENT_PAYLOAD_MAX),
        (0x1E, 0, CLIENT_PAYLOAD_MAX),
    ] {
        let mut bytes = vec![kind];
        bytes.extend_from_slice(&(length as u32).to_be_bytes());
        let mut reader = Cursor::new(bytes);
        let mut payload = Vec::new();
        assert!(matches!(
            read_frame(&mut reader, &mut payload, limit),
            Err(FrameError::Protocol(ErrorCode::BadFrame))
        ));
        assert_eq!(payload.capacity(), 0);
        assert_eq!(reader.position(), 5);
    }
}

#[test]
fn eof_is_clean_only_between_frames() {
    for bytes in [
        vec![OPEN],
        vec![OPEN, 0, 0, 0],
        vec![OPEN, 0, 0, 0, 2, b'{'],
    ] {
        assert!(matches!(
            read_frame(&mut Cursor::new(bytes), &mut Vec::new(), CLIENT_PAYLOAD_MAX),
            Err(FrameError::Protocol(ErrorCode::BadFrame))
        ));
    }
}

#[test]
fn payload_limits_are_inclusive_in_both_directions() -> io::Result<()> {
    for limit in [CLIENT_PAYLOAD_MAX, SERVER_PAYLOAD_MAX] {
        let payload = vec![42; limit];
        let mut bytes = Vec::new();
        write_frame(&mut bytes, SUBMIT, &payload, limit)?;
        let mut received = Vec::new();
        assert!(matches!(
            read_frame(&mut Cursor::new(bytes), &mut received, limit),
            Ok(Some(SUBMIT))
        ));
        assert_eq!(received, payload);
        assert!(write_frame(&mut Vec::new(), SUBMIT, &vec![0; limit + 1], limit).is_err());
    }
    Ok(())
}
