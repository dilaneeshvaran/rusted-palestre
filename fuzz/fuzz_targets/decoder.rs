#![no_main]

use libfuzzer_sys::fuzz_target;
use palestre::decode::decode;
use palestre::fault::Fault;

// any code at any offset, like a jump into an operand: no panic and an instruction inside the code
fuzz_target!(|code: &[u8]| {
    for pc in 0..code.len() {
        match decode(code, pc) {
            Ok((_, size)) => assert!((1..=3).contains(&size) && pc + size <= code.len()),
            Err(fault) => assert!(matches!(fault, Fault::BadOpcode | Fault::Truncated)),
        }
    }
    for pc in [code.len(), code.len() + 1, usize::MAX] {
        assert_eq!(decode(code, pc), Err(Fault::PcOutOfRange));
    }
});
