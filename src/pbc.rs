use crate::fault::Fault;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub constants: Vec<i64>,
    pub code: Vec<u8>,
}
impl Program {
    pub fn load(bytes: &[u8]) -> Result<Self, Fault> {
        if bytes.len() < 12 || &bytes[..4] != b"PBC1" || bytes[4] != 1 || bytes[5] != 0 {
            return Err(Fault::BadHeader);
        }
        let count = usize::from(u16::from_be_bytes([bytes[6], bytes[7]]));
        if count > 4095 {
            return Err(Fault::BadHeader);
        }
        let length_offset = 8 + count * 8;
        let length_bytes = bytes
            .get(length_offset..length_offset + 4)
            .ok_or(Fault::BadHeader)?;
        let code_len = u32::from_be_bytes([
            length_bytes[0],
            length_bytes[1],
            length_bytes[2],
            length_bytes[3],
        ]);
        if !(1..=65535).contains(&code_len) {
            return Err(Fault::BadHeader);
        }
        let code_offset = length_offset + 4;
        if bytes.len() != code_offset + code_len as usize {
            return Err(Fault::BadHeader);
        }

        // allocate only after every size and the complete file have been checked
        let mut constants = Vec::with_capacity(count);
        for index in 0..count {
            let start = 8 + index * 8;
            constants.push(i64::from_be_bytes([
                bytes[start],
                bytes[start + 1],
                bytes[start + 2],
                bytes[start + 3],
                bytes[start + 4],
                bytes[start + 5],
                bytes[start + 6],
                bytes[start + 7],
            ]));
        }
        Ok(Self {
            constants,
            code: bytes[code_offset..].to_vec(),
        })
    }
}
