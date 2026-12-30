use std::path::PathBuf;
use std::process::{Command, Output};

fn header(name: &str, program: &[u8]) -> (Output, Option<Vec<u8>>) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let (input, output) = (
        folder.join(format!("{name}.in")),
        folder.join(format!("{name}.out")),
    );
    std::fs::write(&input, program).unwrap();
    let _ = std::fs::remove_file(&output);
    let result = Command::new(env!("CARGO_BIN_EXE_cartshard"))
        .arg("header")
        .args([&input, &output])
        .output()
        .unwrap();
    (result, std::fs::read(output).ok())
}

#[test]
fn the_header_gets_its_checksum_and_text_and_nothing_else_changes() {
    let mut program = vec![0x55; 0x8000];
    for entry in [0x20, 0x23, 0x26] {
        program[entry] = 0x4C;
    }
    program[0x1000..0x2000].fill(0xFF);
    program[0x1000] = 0x01;
    let (result, cartridge) = header("good", &program);
    assert!(result.status.success(), "{result:?}");
    let cartridge = cartridge.unwrap();
    // 4095 bytes of FF and one of 01, kept on 16 bits, lowest byte first.
    let sum = (0xFFFu32 * 0xFF + 1) as u16;
    assert_eq!(cartridge[..2], sum.to_le_bytes());
    assert_eq!(&cartridge[0x05..0x1E], b"ORIGINAL CARTSHARD SOURCE");
    assert_eq!(
        (&cartridge[2..5], &cartridge[0x1E..]),
        (&program[2..5], &program[0x1E..])
    );
}

#[test]
fn a_wrong_program_is_refused_and_nothing_is_written() {
    let mut no_entry = vec![0; 0x8000];
    no_entry[0x20] = 0x4C;
    for (name, program) in [
        ("empty", vec![]),
        ("short", vec![0x4C; 0x1FFF]),
        ("entry", no_entry),
    ] {
        let (result, cartridge) = header(name, &program);
        assert!(!result.status.success(), "{name}");
        assert!(!result.stderr.is_empty(), "{name}");
        assert_eq!(cartridge, None, "{name}");
    }
}
