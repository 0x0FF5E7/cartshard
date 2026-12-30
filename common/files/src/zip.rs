//! Reads and writes ZIP archives, in memory. Paths found inside are only names: nothing is written on the disk.
//!
//! Without encryption, ZIP64 and archives in several files. The methods are 0, stored, and 8, DEFLATE.

use crate::crc32;
use crate::inflate::{Damaged, inflate};

/// A file that the archive announces. Nothing here is checked before [`read`].
pub struct Entry {
    /// With its folders, separated by `/`. Never use it as a path.
    pub name: String,
    /// Size announced by the archive. The content is refused if it is different.
    pub size: usize,
    crc: u32,
    method: usize,
    packed: usize,
    /// Place of the header in front of the data.
    header: usize,
}

/// More files than any set of games.
const MOST: usize = 10_000;

fn number(bytes: &[u8], at: usize, size: usize) -> Result<usize, Damaged> {
    let bytes = bytes.get(at..at + size).ok_or(Damaged)?;
    Ok(bytes
        .iter()
        .rev()
        .fold(0, |number, &byte| number << 8 | usize::from(byte)))
}

/// The files that the archive announces.
pub fn entries(zip: &[u8]) -> Result<Vec<Entry>, Damaged> {
    // The list is described at the end, before an optional comment.
    let end = zip
        .windows(22)
        .rposition(|bytes| bytes.starts_with(b"PK\x05\x06"))
        .ok_or(Damaged)?;
    let count = number(zip, end + 10, 2)?;
    if count > MOST {
        return Err(Damaged);
    }
    let mut at = number(zip, end + 16, 4)?;
    let mut entries = Vec::new();
    for _ in 0..count {
        if number(zip, at, 4)? != 0x0201_4B50 {
            return Err(Damaged);
        }
        let name = number(zip, at + 28, 2)?;
        entries.push(Entry {
            name: String::from_utf8_lossy(zip.get(at + 46..at + 46 + name).ok_or(Damaged)?).into(),
            method: number(zip, at + 10, 2)?,
            crc: number(zip, at + 16, 4)? as u32,
            packed: number(zip, at + 20, 4)?,
            size: number(zip, at + 24, 4)?,
            header: number(zip, at + 42, 4)?,
        });
        at += 46 + name + number(zip, at + 30, 2)? + number(zip, at + 32, 2)?;
    }
    Ok(entries)
}

/// The content of one file. Check its announced size first.
pub fn read(zip: &[u8], entry: &Entry) -> Result<Vec<u8>, Damaged> {
    if number(zip, entry.header, 4)? != 0x0403_4B50 {
        return Err(Damaged);
    }
    let names = number(zip, entry.header + 26, 2)? + number(zip, entry.header + 28, 2)?;
    let start = entry.header + 30 + names;
    let packed = zip.get(start..start + entry.packed).ok_or(Damaged)?;
    let bytes = match entry.method {
        0 => packed.to_vec(),
        8 => inflate(packed, entry.size)?,
        _ => return Err(Damaged),
    };
    if bytes.len() != entry.size || crc32(&bytes) != entry.crc {
        return Err(Damaged);
    }
    Ok(bytes)
}

/// An archive of these files, without compression. `None` when they are too many or too large for this format.
pub fn write(files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    if files.len() > MOST {
        return None;
    }
    let (mut zip, mut list) = (Vec::new(), Vec::new());
    for (name, content) in files {
        let header = u32::try_from(zip.len()).ok()?;
        let size = u32::try_from(content.len()).ok()?;
        // Version 2.0, names in UTF-8, no compression, and the first day that the format knows.
        let mut facts = Vec::new();
        for value in [20, 1 << 11, 0, 0, 0x21] {
            facts.extend(u16::to_le_bytes(value));
        }
        for value in [crc32(content), size, size] {
            facts.extend(value.to_le_bytes());
        }
        facts.extend(u16::try_from(name.len()).ok()?.to_le_bytes());
        facts.extend([0; 2]);
        zip.extend(b"PK\x03\x04");
        zip.extend(&facts);
        zip.extend(name.as_bytes());
        zip.extend(content);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&facts);
        list.extend([0; 10]);
        list.extend(header.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let start = u32::try_from(zip.len()).ok()?;
    let count = u16::try_from(files.len()).ok()?;
    zip.extend(&list);
    zip.extend(b"PK\x05\x06\x00\x00\x00\x00");
    zip.extend([count.to_le_bytes(); 2].as_flattened());
    zip.extend(u32::try_from(list.len()).ok()?.to_le_bytes());
    zip.extend(start.to_le_bytes());
    zip.extend([0; 2]);
    Some(zip)
}
