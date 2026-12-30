use std::io::ErrorKind;
use std::path::PathBuf;

use cartshard_files::{read, write};

/// An empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn names(folder: &PathBuf) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_file_is_written_replaced_and_read_back() {
    let folder = folder("replace");
    let path = folder.join("new folder/save");
    write(&path, b"first").unwrap();
    write(&path, b"second").unwrap();
    assert_eq!(read(&path, 6).unwrap(), b"second");
    assert_eq!(names(&folder.join("new folder")), ["save"]);
}

#[test]
fn a_file_that_is_too_large_is_refused_with_its_name() {
    let path = folder("large").join("game");
    write(&path, &[0; 11]).unwrap();
    let error = read(&path, 10).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::FileTooLarge);
    assert!(error.to_string().contains("game"), "{error}");
}

#[test]
fn a_failed_write_keeps_the_previous_file() {
    let folder = folder("failed");
    let path = folder.join("save");
    write(&path, b"previous").unwrap();
    // The temporary name is taken by a folder, so nothing can be written there.
    std::fs::create_dir(folder.join("save.tmp")).unwrap();
    assert!(write(&path, b"next").is_err());
    assert_eq!(read(&path, 100).unwrap(), b"previous");
}
