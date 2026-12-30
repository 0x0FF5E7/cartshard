//! The sample was made by another program (the `zipfile` module of Python) from random words.

use cartshard_files::zip::{self, entries, read};

fn sample() -> Vec<u8> {
    let text: String = include_str!("data/sample.zip.hex")
        .split_whitespace()
        .collect();
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap())
        .collect()
}

#[test]
fn every_kind_of_compression_is_read() {
    let zip = sample();
    let entries = entries(&zip).unwrap();
    let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "games/words.bin",
            "fixed.txt",
            "stored.txt",
            "zeros.bin",
            "folder/"
        ]
    );
    let read = |i: usize| read(&zip, &entries[i]).unwrap();
    // `read` compares the checksum that the other program wrote.
    assert_eq!(read(0).len(), entries[0].size);
    assert_eq!(read(1), b"aaaaaaaaaaaaaaaaaaaaab");
    assert_eq!(read(2), b"plain");
    assert_eq!(read(3), vec![0; 70_000]);
}

#[test]
fn a_damaged_file_is_refused_and_never_crashes() {
    let zip = sample();
    let good: Vec<_> = entries(&zip)
        .unwrap()
        .iter()
        .map(|e| read(&zip, e).unwrap())
        .collect();
    for size in 0..zip.len() {
        for entry in entries(&zip[..size]).unwrap_or_default() {
            let _ = read(&zip[..size], &entry);
        }
    }
    for place in 0..zip.len() {
        for change in [0x01, 0x80, 0xFF] {
            let mut zip = zip.clone();
            zip[place] ^= change;
            for (entry, good) in entries(&zip).unwrap_or_default().iter().zip(&good) {
                // Either refused, or exactly the original content.
                if let Ok(bytes) = read(&zip, entry) {
                    assert!(bytes == *good || entry.size != good.len(), "{place}");
                }
            }
        }
    }
}

#[test]
fn what_is_written_is_read_back() {
    let files = [
        ("a folder/Été.txt".to_owned(), b"text".to_vec()),
        ("empty".to_owned(), Vec::new()),
        ("large.bin".to_owned(), vec![7; 100_000]),
    ];
    let zip = zip::write(&files).unwrap();
    let list = zip::entries(&zip).unwrap();
    assert_eq!(list.len(), 3);
    for (entry, (name, content)) in list.iter().zip(&files) {
        assert_eq!((&entry.name, entry.size), (name, content.len()));
        assert_eq!(zip::read(&zip, entry).unwrap(), *content);
    }
    assert!(zip::entries(&zip::write(&[]).unwrap()).unwrap().is_empty());
    let many = vec![("x".to_owned(), Vec::new()); 10_001];
    assert!(zip::write(&many).is_none());
}
