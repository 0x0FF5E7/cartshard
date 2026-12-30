use std::process::Command;

#[test]
fn the_measure_shows_both_modes_and_their_ratio() {
    let built = |name| {
        format!(
            "{}/../../consoles/gamate/asm/built/{name}",
            env!("CARGO_MANIFEST_DIR")
        )
    };
    let result = Command::new(env!("CARGO_BIN_EXE_cartshard"))
        .args([
            "bench",
            &built("lantern_run.bin"),
            &built("lantern_run_start.csreplay"),
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let text = String::from_utf8(result.stdout).unwrap();
    for word in [
        "CPU only",
        "whole machine",
        "interpreter",
        "native",
        "times faster",
        "compilation",
        "10 runs",
    ] {
        assert!(text.contains(word), "{word} is missing from:\n{text}");
    }
}
