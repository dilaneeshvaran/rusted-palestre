use super::messages::{ErrorCode, ACTED, DREW, SENSED};
use crate::fault::Fault;

#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    Value(i64),
    Fault(Fault),
    Acted(bool),
}

pub fn parse_reply(kind: u8, payload: &[u8]) -> Result<Reply, ErrorCode> {
    // callback replies have one field, so fixed storage also covers escaped names
    let mut json = ReplyReader {
        bytes: payload,
        position: 0,
    };
    json.take(b'{')?;
    let mut text = [0; 32];
    let length = json.string(&mut text)?;
    json.take(b':')?;
    let reply = match (kind, &text[..length]) {
        (SENSED | DREW, b"value") => Reply::Value(json.integer()?),
        (SENSED, b"fault") => {
            let length = json.string(&mut text)?;
            let fault = runtime_fault(&text[..length]).ok_or(ErrorCode::BadFrame)?;
            Reply::Fault(fault)
        }
        (ACTED, b"ok") => Reply::Acted(json.boolean()?),
        _ => return Err(ErrorCode::BadFrame),
    };
    json.take(b'}')?;
    json.space();
    if json.position != payload.len() {
        return Err(ErrorCode::BadFrame);
    }
    Ok(reply)
}

pub(crate) fn runtime_fault(name: &[u8]) -> Option<Fault> {
    [
        Fault::BadConst,
        Fault::BadOpcode,
        Fault::Truncated,
        Fault::PcOutOfRange,
        Fault::BadJump,
        Fault::StackUnderflow,
        Fault::StackOverflow,
        Fault::CallStackOverflow,
        Fault::CallStackUnderflow,
        Fault::OutOfGas,
        Fault::DivByZero,
        Fault::OutOfBounds,
        Fault::BadSensor,
        Fault::BadAction,
        Fault::AlreadyActed,
    ]
    .into_iter()
    .find(|fault| fault.as_str().as_bytes() == name)
}

struct ReplyReader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl ReplyReader<'_> {
    fn space(&mut self) {
        while matches!(
            self.bytes.get(self.position),
            Some(b' ' | b'\t' | b'\n' | b'\r')
        ) {
            self.position += 1;
        }
    }

    fn take(&mut self, byte: u8) -> Result<(), ErrorCode> {
        self.space();
        if self.bytes.get(self.position) != Some(&byte) {
            return Err(ErrorCode::BadFrame);
        }
        self.position += 1;
        Ok(())
    }

    fn next(&mut self) -> Result<u8, ErrorCode> {
        let byte = self
            .bytes
            .get(self.position)
            .copied()
            .ok_or(ErrorCode::BadFrame)?;
        self.position += 1;
        Ok(byte)
    }

    fn string(&mut self, text: &mut [u8; 32]) -> Result<usize, ErrorCode> {
        self.take(b'"')?;
        let mut length = 0;
        loop {
            let mut byte = self.next()?;
            if byte == b'"' {
                return Ok(length);
            }
            if byte == b'\\' {
                byte = self.escape()?;
            }
            // all field names and fault names in a callback are printable ASCII
            if !(0x20..=0x7E).contains(&byte) || length == text.len() {
                return Err(ErrorCode::BadFrame);
            }
            text[length] = byte;
            length += 1;
        }
    }

    fn escape(&mut self) -> Result<u8, ErrorCode> {
        match self.next()? {
            byte @ (b'"' | b'\\' | b'/') => Ok(byte),
            b'u' => {
                let mut value = 0u16;
                for _ in 0..4 {
                    let digit = char::from(self.next()?)
                        .to_digit(16)
                        .ok_or(ErrorCode::BadFrame)?;
                    value = value * 16 + digit as u16;
                }
                u8::try_from(value).map_err(|_| ErrorCode::BadFrame)
            }
            _ => Err(ErrorCode::BadFrame),
        }
    }

    fn integer(&mut self) -> Result<i64, ErrorCode> {
        self.space();
        let start = self.position;
        if self.bytes.get(self.position) == Some(&b'-') {
            self.position += 1;
        }
        let first = self.next()?;
        if !first.is_ascii_digit() {
            return Err(ErrorCode::BadFrame);
        }
        while self
            .bytes
            .get(self.position)
            .is_some_and(u8::is_ascii_digit)
        {
            if first == b'0' {
                return Err(ErrorCode::BadFrame);
            }
            self.position += 1;
        }
        let number = std::str::from_utf8(&self.bytes[start..self.position])
            .map_err(|_| ErrorCode::BadFrame)?;
        number.parse().map_err(|_| ErrorCode::BadFrame)
    }

    fn boolean(&mut self) -> Result<bool, ErrorCode> {
        self.space();
        let remaining = &self.bytes[self.position..];
        if remaining.starts_with(b"true") {
            self.position += 4;
            Ok(true)
        } else if remaining.starts_with(b"false") {
            self.position += 5;
            Ok(false)
        } else {
            Err(ErrorCode::BadFrame)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_accept_bounds_whitespace_and_escaped_names() {
        for value in [i64::MIN, -1, 0, i64::MAX] {
            let json = format!(" {{ \"value\" : {value} }} \n");
            assert_eq!(parse_reply(DREW, json.as_bytes()), Ok(Reply::Value(value)));
        }
        assert_eq!(
            parse_reply(ACTED, br#"{"ok":true}"#),
            Ok(Reply::Acted(true))
        );
        assert_eq!(
            parse_reply(SENSED, br#"{"\u0076alue":-0}"#),
            Ok(Reply::Value(0))
        );
        assert_eq!(
            parse_reply(SENSED, br#"{"fault":"\u0042adSensor"}"#),
            Ok(Reply::Fault(Fault::BadSensor))
        );
        for fault in [
            Fault::BadConst,
            Fault::BadOpcode,
            Fault::Truncated,
            Fault::PcOutOfRange,
            Fault::BadJump,
            Fault::StackUnderflow,
            Fault::StackOverflow,
            Fault::CallStackOverflow,
            Fault::CallStackUnderflow,
            Fault::OutOfGas,
            Fault::DivByZero,
            Fault::OutOfBounds,
            Fault::BadSensor,
            Fault::BadAction,
            Fault::AlreadyActed,
        ] {
            let json = format!("{{\"fault\":\"{fault}\"}}");
            assert_eq!(
                parse_reply(SENSED, json.as_bytes()),
                Ok(Reply::Fault(fault))
            );
        }
    }

    #[test]
    fn replies_reject_incomplete_ambiguous_or_invalid_payloads() {
        for json in [
            "",
            "null",
            "[]",
            "{}",
            "{\"value\":1,\"fault\":null}",
            "{\"value\":1,\"value\":2}",
            "{\"value\":1}{}",
            "{\"value\":null}",
            "{\"value\":true}",
            "{\"value\":01}",
            "{\"value\":+1}",
            "{\"value\":1.0}",
            "{\"value\":1e0}",
            "{\"value\":9223372036854775808}",
            "{\"value\":-9223372036854775809}",
            "{\"fault\":\"BadHeader\"}",
            "{\"fault\":\"badSensor\"}",
            "{\"fault\":\"\\uD800\"}",
            "{\"fault\":\"Bad\\nSensor\"}",
            "{\"fault\":\"BadSensor}",
            "{\"fault\":\"\\uQQQQ\"}",
        ] {
            assert_eq!(
                parse_reply(SENSED, json.as_bytes()),
                Err(ErrorCode::BadFrame),
                "{json}"
            );
        }
        assert_eq!(
            parse_reply(ACTED, br#"{"ok":falsee}"#),
            Err(ErrorCode::BadFrame)
        );
        assert_eq!(
            parse_reply(DREW, br#"{"fault":"BadSensor"}"#),
            Err(ErrorCode::BadFrame)
        );
    }
}
