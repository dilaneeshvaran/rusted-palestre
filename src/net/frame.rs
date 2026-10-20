use std::io::{self, Read, Write};

use super::messages::ErrorCode;

pub const CLIENT_PAYLOAD_MAX: usize = 98307;
pub const SERVER_PAYLOAD_MAX: usize = 4194304;

#[derive(Debug)]
pub enum FrameError {
    Io(io::Error),
    Protocol(ErrorCode),
}

pub fn read_frame(
    reader: &mut impl Read,
    payload: &mut Vec<u8>,
    limit: usize,
) -> Result<Option<u8>, FrameError> {
    let mut header = [0; 5];
    loop {
        match reader.read(&mut header[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(FrameError::Io(error)),
        }
    }
    read_exact(reader, &mut header[1..])?;
    let length = u32::from_be_bytes([header[1], header[2], header[3], header[4]]) as usize;
    // reject the header before resizing or reading an oversized payload
    if !(0x11..=0x1D).contains(&header[0]) || length > limit {
        return Err(FrameError::Protocol(ErrorCode::BadFrame));
    }
    payload.resize(length, 0);
    read_exact(reader, payload)?;
    Ok(Some(header[0]))
}

fn read_exact(reader: &mut impl Read, bytes: &mut [u8]) -> Result<(), FrameError> {
    match reader.read_exact(bytes) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
            Err(FrameError::Protocol(ErrorCode::BadFrame))
        }
        Err(error) => Err(FrameError::Io(error)),
    }
}

pub fn write_frame(
    writer: &mut impl Write,
    kind: u8,
    payload: &[u8],
    limit: usize,
) -> io::Result<()> {
    if !(0x11..=0x1D).contains(&kind) || payload.len() > limit {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid frame"));
    }
    let length = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "payload too large"))?;
    let mut header = [0; 5];
    header[0] = kind;
    header[1..].copy_from_slice(&length.to_be_bytes());
    writer.write_all(&header)?;
    writer.write_all(payload)
}
