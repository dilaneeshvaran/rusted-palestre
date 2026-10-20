use palestre::fault::Fault;
use palestre::pbc::Program;

fn file(constants: &[i64], code: &[u8]) -> Vec<u8> {
    let mut bytes = b"PBC1\x01\x00".to_vec();
    bytes.extend_from_slice(&(constants.len() as u16).to_be_bytes());
    for value in constants {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes.extend_from_slice(&(code.len() as u32).to_be_bytes());
    bytes.extend_from_slice(code);
    bytes
}

#[test]
fn loads_signed_big_endian_constants_and_preserves_code() {
    let constants = [i64::MIN, -1, 0, 0x0102030405060708, i64::MAX];
    let code = [0x02, 0xFF, 0x80, 0x00];
    assert_eq!(
        Program::load(&file(&constants, &code)).unwrap(),
        Program {
            constants: constants.to_vec(),
            code: code.to_vec()
        }
    );
    assert!(Program::load(&file(&[], &[0]))
        .unwrap()
        .constants
        .is_empty());
}

#[test]
fn rejects_every_truncation_and_extra_bytes() {
    let bytes = file(&[42, -7], &[0x02, 0, 1, 0]);
    for end in 0..bytes.len() {
        assert_eq!(
            Program::load(&bytes[..end]),
            Err(Fault::BadHeader),
            "length {end}"
        );
    }
    let mut extra = bytes;
    extra.push(0);
    assert_eq!(Program::load(&extra), Err(Fault::BadHeader));
}

#[test]
fn rejects_bad_magic_version_flags_and_constant_count() {
    for (offset, value) in [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (4, 2), (5, 1)] {
        let mut bytes = file(&[], &[0]);
        bytes[offset] = value;
        assert_eq!(Program::load(&bytes), Err(Fault::BadHeader));
    }
    for count in [4096_u16, u16::MAX] {
        let mut bytes = file(&[], &[0]);
        bytes[6..8].copy_from_slice(&count.to_be_bytes());
        assert_eq!(Program::load(&bytes), Err(Fault::BadHeader));
    }
}

#[test]
fn rejects_zero_oversized_and_false_code_lengths() {
    for length in [0_u32, 2, 65536, u32::MAX] {
        let mut bytes = file(&[], &[0]);
        bytes[8..12].copy_from_slice(&length.to_be_bytes());
        assert_eq!(Program::load(&bytes), Err(Fault::BadHeader));
    }
}

#[test]
fn accepts_maximum_constants_and_code_sizes() {
    let constants = vec![i64::MIN; 4095];
    let code = vec![0; 65535];
    let program = Program::load(&file(&constants, &code)).unwrap();
    assert_eq!(program.constants, constants);
    assert_eq!(program.code, code);
}

#[test]
fn loader_leaves_opcode_validation_to_execution() {
    assert_eq!(Program::load(&file(&[], &[0xFF])).unwrap().code, [0xFF]);
}
