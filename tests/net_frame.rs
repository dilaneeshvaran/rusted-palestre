use std::io::{self, Cursor, Read, Write};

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
        (OPEN, u32::MAX as usize, CLIENT_PAYLOAD_MAX),
        (OPEN, u32::MAX as usize, SERVER_PAYLOAD_MAX),
        (0x10, 0, CLIENT_PAYLOAD_MAX),
        (0x1E, 0, CLIENT_PAYLOAD_MAX),
    ] {
        let mut bytes = vec![kind];
        bytes.extend_from_slice(&(length as u32).to_be_bytes());
        bytes.extend_from_slice(b"unread payload");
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
    let frame = [OPEN, 0, 0, 0, 3, 0x00, 0xFF, 0x42];
    for end in 1..frame.len() {
        assert!(matches!(
            read_frame(&mut &frame[..end], &mut Vec::new(), CLIENT_PAYLOAD_MAX),
            Err(FrameError::Protocol(ErrorCode::BadFrame))
        ));
    }
    assert!(matches!(
        read_frame(&mut io::empty(), &mut Vec::new(), CLIENT_PAYLOAD_MAX),
        Ok(None)
    ));
}

#[test]
fn payload_limits_are_inclusive_in_both_directions() -> io::Result<()> {
    assert_eq!(CLIENT_PAYLOAD_MAX, 98307);
    assert_eq!(SERVER_PAYLOAD_MAX, 4194304);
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
        let mut output = Vec::new();
        let error = write_frame(&mut output, SUBMIT, &vec![0; limit + 1], limit).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(output.is_empty());
    }
    Ok(())
}

struct InterruptedReader {
    bytes: ByteReader,
    interrupt_next: bool,
}

impl Read for InterruptedReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.interrupt_next {
            self.interrupt_next = false;
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.interrupt_next = true;
        self.bytes.read(buffer)
    }
}

struct ShortWriter {
    bytes: Vec<u8>,
    interrupt_next: bool,
}

impl Write for ShortWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if self.interrupt_next {
            self.interrupt_next = false;
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.interrupt_next = true;
        let count = buffer.len().min(2);
        self.bytes.extend_from_slice(&buffer[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct ErrorReader(io::ErrorKind);

impl Read for ErrorReader {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(self.0.into())
    }
}

struct FailingWriter {
    bytes: Vec<u8>,
    stop_after: usize,
    error: Option<io::ErrorKind>,
}

impl Write for FailingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if self.bytes.len() == self.stop_after {
            return match self.error {
                Some(kind) => Err(kind.into()),
                None => Ok(0),
            };
        }
        let count = buffer.len().min(self.stop_after - self.bytes.len());
        self.bytes.extend_from_slice(&buffer[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn wire_length_is_four_byte_big_endian() -> io::Result<()> {
    let payload = vec![0xA5; 0x0001_0203];
    let mut encoded = Vec::new();
    write_frame(&mut encoded, SUBMIT, &payload, CLIENT_PAYLOAD_MAX)?;
    assert_eq!(&encoded[..5], &[SUBMIT, 0, 1, 2, 3]);
    assert_eq!(&encoded[5..], payload);

    let mut literal = vec![SUBMIT, 0, 1, 2, 3];
    literal.extend_from_slice(&payload);
    let mut received = Vec::new();
    assert!(matches!(
        read_frame(&mut Cursor::new(literal), &mut received, CLIENT_PAYLOAD_MAX),
        Ok(Some(SUBMIT))
    ));
    assert_eq!(received, payload);
    Ok(())
}

#[test]
fn all_frame_types_are_checked_on_read_and_write() {
    for kind in 0..=u8::MAX {
        let header = [kind, 0, 0, 0, 0];
        let mut payload = Vec::new();
        let result = read_frame(&mut &header[..], &mut payload, CLIENT_PAYLOAD_MAX);
        let mut output = Vec::new();
        let written = write_frame(&mut output, kind, &[], CLIENT_PAYLOAD_MAX);
        if (0x11..=0x1D).contains(&kind) {
            assert!(matches!(result, Ok(Some(actual)) if actual == kind));
            assert!(written.is_ok());
            assert_eq!(output, header);
        } else {
            assert!(matches!(
                result,
                Err(FrameError::Protocol(ErrorCode::BadFrame))
            ));
            assert_eq!(written.unwrap_err().kind(), io::ErrorKind::InvalidInput);
            assert!(output.is_empty());
            assert_eq!(payload.capacity(), 0);
        }
    }
}

#[test]
fn empty_frames_preserve_the_next_frame_boundary() {
    let bytes = [OPEN, 0, 0, 0, 0, SUBMIT, 0, 0, 0, 1, 0xFF];
    let mut reader = Cursor::new(bytes);
    let mut payload = vec![42; 10];
    assert!(matches!(
        read_frame(&mut reader, &mut payload, CLIENT_PAYLOAD_MAX),
        Ok(Some(OPEN))
    ));
    assert!(payload.is_empty());
    assert_eq!(reader.position(), 5);
    assert!(matches!(
        read_frame(&mut reader, &mut payload, CLIENT_PAYLOAD_MAX),
        Ok(Some(SUBMIT))
    ));
    assert_eq!(payload, [0xFF]);
    assert_eq!(reader.position(), 11);
    assert!(matches!(
        read_frame(&mut reader, &mut payload, CLIENT_PAYLOAD_MAX),
        Ok(None)
    ));
}

#[test]
fn interrupted_reads_resume_in_the_header_and_payload() {
    let mut reader = InterruptedReader {
        bytes: ByteReader(Cursor::new(vec![SUBMIT, 0, 0, 0, 3, 0, 255, 42])),
        interrupt_next: true,
    };
    let mut payload = Vec::new();
    assert!(matches!(
        read_frame(&mut reader, &mut payload, CLIENT_PAYLOAD_MAX),
        Ok(Some(SUBMIT))
    ));
    assert_eq!(payload, [0, 255, 42]);
    assert!(matches!(
        read_frame(&mut reader, &mut payload, CLIENT_PAYLOAD_MAX),
        Ok(None)
    ));
}

#[test]
fn partial_and_interrupted_writes_emit_complete_consecutive_frames() -> io::Result<()> {
    let mut writer = ShortWriter {
        bytes: Vec::new(),
        interrupt_next: true,
    };
    write_frame(&mut writer, OPEN, b"{}", CLIENT_PAYLOAD_MAX)?;
    write_frame(&mut writer, SUBMIT, &[0, 255, 42], CLIENT_PAYLOAD_MAX)?;
    assert_eq!(
        writer.bytes,
        [OPEN, 0, 0, 0, 2, b'{', b'}', SUBMIT, 0, 0, 0, 3, 0, 255, 42]
    );
    Ok(())
}

#[test]
fn read_errors_are_not_reported_as_clean_eof_or_bad_frames() {
    let frame = [SUBMIT, 0, 0, 0, 3, 0, 255, 42];
    for end in 0..frame.len() {
        for kind in [io::ErrorKind::ConnectionReset, io::ErrorKind::TimedOut] {
            let mut reader = Cursor::new(&frame[..end]).chain(ErrorReader(kind));
            let result = read_frame(&mut reader, &mut Vec::new(), CLIENT_PAYLOAD_MAX);
            assert!(matches!(result, Err(FrameError::Io(error)) if error.kind() == kind));
        }
    }
}

#[test]
fn write_errors_propagate_after_any_partial_header_or_payload() {
    let frame = [SUBMIT, 0, 0, 0, 3, 0, 255, 42];
    for stop_after in 0..frame.len() {
        for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::TimedOut] {
            let mut writer = FailingWriter {
                bytes: Vec::new(),
                stop_after,
                error: Some(kind),
            };
            let error =
                write_frame(&mut writer, SUBMIT, &[0, 255, 42], CLIENT_PAYLOAD_MAX).unwrap_err();
            assert_eq!(error.kind(), kind);
            assert_eq!(writer.bytes, frame[..stop_after]);
        }
    }
}

#[test]
fn a_writer_that_stops_making_progress_returns_write_zero() {
    let frame = [SUBMIT, 0, 0, 0, 3, 0, 255, 42];
    for stop_after in 0..frame.len() {
        let mut writer = FailingWriter {
            bytes: Vec::new(),
            stop_after,
            error: None,
        };
        let error =
            write_frame(&mut writer, SUBMIT, &[0, 255, 42], CLIENT_PAYLOAD_MAX).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::WriteZero);
        assert_eq!(writer.bytes, frame[..stop_after]);
    }
}
