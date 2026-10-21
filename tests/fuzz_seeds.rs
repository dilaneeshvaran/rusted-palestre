//! replays the fuzz seeds, and any failure saved next to them, through the fuzz properties on stable
use std::fs;
use std::path::Path;

use palestre::decode::decode;
use palestre::fault::Fault;
use palestre::pbc::Program;

fn seeds(target: &str) -> Vec<(String, Vec<u8>)> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fuzz/seeds")
        .join(target);
    let mut seeds: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read(&path).unwrap())
        })
        .collect();
    seeds.sort();
    seeds
}

/// same encoding as fuzz/fuzz_targets/loader.rs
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

#[test]
fn loader_seeds_keep_the_fuzz_properties() {
    let seeds = seeds("loader");
    assert!(seeds.len() >= 15);
    for (name, bytes) in seeds {
        // only the seeds named valid-* are well-formed files
        match Program::load(&bytes) {
            Ok(program) => {
                assert!(name.starts_with("valid-"), "{name}");
                assert_eq!(encode(&program), bytes, "{name}");
            }
            Err(fault) => {
                assert!(!name.starts_with("valid-"), "{name}");
                assert_eq!(fault, Fault::BadHeader, "{name}");
            }
        }
    }
}

#[test]
fn the_largest_valid_seed_sits_exactly_on_both_size_limits() {
    let bytes =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds/loader/valid-max.pbc"))
            .unwrap();
    let program = Program::load(&bytes).unwrap();
    assert_eq!((program.constants.len(), program.code.len()), (4095, 65535));
    assert_eq!(bytes.len(), 98307);
}

#[test]
fn decoder_seeds_keep_the_fuzz_properties() {
    let seeds = seeds("decoder");
    assert!(seeds.len() >= 6);
    for (name, code) in seeds {
        for pc in 0..code.len() {
            match decode(&code, pc) {
                Ok((_, size)) => {
                    assert!(
                        (1..=3).contains(&size) && pc + size <= code.len(),
                        "{name} at {pc}"
                    )
                }
                Err(fault) => assert!(
                    matches!(fault, Fault::BadOpcode | Fault::Truncated),
                    "{name} at {pc}"
                ),
            }
        }
        assert_eq!(
            decode(&code, code.len()),
            Err(Fault::PcOutOfRange),
            "{name}"
        );
    }
}
