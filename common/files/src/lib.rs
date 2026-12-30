//! Safe reading and writing of files. Every error names the file.
//!
//! Every file is hostile: it can be damaged, or made to harm. The rules of this crate:
//!
//! - A size is checked before memory is reserved, so a file cannot claim to be larger than it is.
//! - Nothing is written at a path found inside a file.
//! - A wrong file gives a typed error. It never stops the program.
//!
//! The formats are small parts of public standards, written here instead of using a library: ZIP and DEFLATE (PKWARE APPNOTE,
//! RFC 1951), PNG (W3C), TOML 1.0. Each module says what it does not support.
//!
//! Wiki: *File-Formats*.

pub mod inflate;
pub mod png;
pub mod toml;
pub mod zip;

use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::{Path, PathBuf};

/// Reads a whole file, unless it is larger than `largest` bytes.
pub fn read(path: &Path, largest: u64) -> Result<Vec<u8>> {
    let read = || {
        let mut bytes = Vec::new();
        // The size announced by the system is not enough: some files have none, or grow.
        File::open(path)?
            .take(largest + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > largest {
            return Err(Error::new(
                ErrorKind::FileTooLarge,
                format!("larger than {largest} bytes"),
            ));
        }
        Ok(bytes)
    };
    read().map_err(|error| explain(path, &error))
}

/// Writes under a temporary name, checks, then renames. A failure or a power cut leaves the previous file as it was.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    let write = || {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut file = File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        if std::fs::read(&temporary)? != bytes {
            return Err(Error::other("the disk did not keep what was written"));
        }
        std::fs::rename(&temporary, path)
    };
    write().map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        explain(path, &error)
    })
}

fn explain(path: &Path, error: &Error) -> Error {
    Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// The checksum of ZIP and PNG.
fn crc32(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut i = 0;
        while i < 256 {
            let mut value = i as u32;
            let mut bit = 0;
            while bit < 8 {
                value = (value >> 1) ^ ((value & 1) * 0xEDB8_8320);
                bit += 1;
            }
            table[i] = value;
            i += 1;
        }
        table
    };
    !bytes.iter().fold(!0, |crc: u32, &byte| {
        (crc >> 8) ^ TABLE[usize::from(crc as u8 ^ byte)]
    })
}
