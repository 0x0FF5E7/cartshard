//! The cartridge header described on the wiki page Gamate-Cartridges.

/// Same length as the text of commercial cartridges, which the open BIOS does not ask for.
const TEXT: &[u8; 25] = b"ORIGINAL CARTSHARD SOURCE";
const JMP: u8 = 0x4C;

/// Fills the checksum and the text of a program linked at 6000.
pub fn add(program: &mut [u8]) -> Result<(), String> {
    let checked = program
        .get(0x1000..0x2000)
        .ok_or("the program must reach at least address 7FFF")?;
    let sum = checked
        .iter()
        .fold(0u16, |sum, &byte| sum.wrapping_add(byte.into()));
    for (offset, name) in [(0x20, "start"), (0x23, "NMI"), (0x26, "IRQ")] {
        if program[offset] != JMP {
            return Err(format!(
                "the {name} entry at {:04X} must be a JMP",
                0x6000 + offset
            ));
        }
    }
    program[..2].copy_from_slice(&sum.to_le_bytes());
    program[0x05..0x1E].copy_from_slice(TEXT);
    Ok(())
}
