use cartshard_files::{inflate, png};

/// Reads the parts of a PNG file.
fn chunks(mut png: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut chunks = Vec::new();
    png = png.strip_prefix(b"\x89PNG\r\n\x1A\n").unwrap();
    while !png.is_empty() {
        let size = u32::from_be_bytes(png[..4].try_into().unwrap()) as usize;
        chunks.push((&png[4..8], &png[8..8 + size]));
        png = &png[12 + size..];
    }
    chunks
}

#[test]
fn an_image_is_written_and_read_back() {
    let (width, height) = (300, 7);
    let pixels: Vec<u8> = (0..width * height * 4)
        .map(|i| {
            if i % 4 == 3 {
                255
            } else {
                (i / 40 * 37 % 251) as u8
            }
        })
        .collect();
    let png = png::write(width, height, &pixels);
    let chunks = chunks(&png);
    assert_eq!(
        chunks[0],
        (
            b"IHDR".as_slice(),
            [0, 0, 1, 44, 0, 0, 0, 7, 8, 2, 0, 0, 0].as_slice()
        )
    );
    assert_eq!(chunks.last().unwrap().0, b"IEND");
    let data = chunks[1].1;
    let lines = inflate::inflate(&data[2..], 1 << 20).unwrap();
    assert_eq!(lines.len(), 7 * (1 + 900));
    let mut above = vec![0u8; 900];
    for (y, line) in lines.chunks(901).enumerate() {
        assert_eq!(
            line[0], 2,
            "each line holds its difference from the one above"
        );
        for x in 0..900 {
            above[x] = above[x].wrapping_add(line[1 + x]);
        }
        let expected: Vec<u8> = pixels[y * 1200..][..1200]
            .chunks(4)
            .flat_map(|p| &p[..3])
            .copied()
            .collect();
        assert_eq!(above, expected, "line {y}");
    }
}

#[test]
fn a_large_enlarged_picture_stays_small() {
    let pixels = vec![0x55; 2240 * 2100 * 4];
    assert!(png::write(2240, 2100, &pixels).len() < 200_000);
}

#[test]
fn a_smaller_picture_is_the_average_of_the_large_one() {
    let (white, clear) = ([255; 4], [0; 4]);
    let red = [200, 0, 0, 255];
    let picture = |width, height, pixels: &[[u8; 4]]| png::Picture {
        width,
        height,
        pixels: pixels.as_flattened().to_vec(),
    };
    // Two squares of 2×2: white and red, then red and clear.
    let large = picture(4, 2, &[white, red, red, clear, red, white, clear, red]);
    let small = large.clone().within(2);
    assert_eq!(
        small,
        picture(2, 1, &[[227, 127, 127, 255], [200, 0, 0, 127]])
    );
    assert_eq!(large.clone().within(4), large);
    let line = picture(300, 1, &[red; 300]).within(48);
    assert_eq!((line.width, line.height), (48, 1));
    assert_eq!(line.pixels, [red; 48].as_flattened());
}
