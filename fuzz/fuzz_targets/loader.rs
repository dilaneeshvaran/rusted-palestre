#![no_main]

use libfuzzer_sys::fuzz_target;
use palestre::fault::Fault;
use palestre::pbc::Program;

// any bytes: no panic, BadHeader as the only error, and an accepted file is exactly its own encoding
fuzz_target!(|bytes: &[u8]| {
    match Program::load(bytes) {
        Ok(program) => {
            assert!(program.constants.len() <= 4095);
            assert!((1..=65535).contains(&program.code.len()));
            assert_eq!(encode(&program), bytes);
        }
        Err(fault) => assert_eq!(fault, Fault::BadHeader),
    }
});

fn encode(program: &Program) -> Vec<u8> {
    let mut bytes = b"PBC1\x01\x00".to_vec();
    bytes.extend_from_slice(&(program.constants.len() as u16).to_be_bytes());
    for value in &program.constants {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes.extend_from_slice(&(program.code.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&program.code);
    bytes
}
