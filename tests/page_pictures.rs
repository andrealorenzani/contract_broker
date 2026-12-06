// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The pictures of the project page: PNG with a transparent background (REQ-144).

use std::{collections::VecDeque, fs::File, path::Path};

const PICTURES: [&str; 4] = [
    "contract_testing",
    "maven_to_spring",
    "incident_impact",
    "security",
];

/// Decodes a picture into RGBA pixels, whatever its colour type.
fn decode(path: &Path) -> (u32, u32, Vec<u8>) {
    let mut decoder = png::Decoder::new(std::io::BufReader::new(File::open(path).unwrap()));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    let samples = info.color_type.samples();
    assert!(
        matches!(
            info.color_type,
            png::ColorType::Rgba | png::ColorType::GrayscaleAlpha
        ),
        "{}: no alpha channel ({:?})",
        path.display(),
        info.color_type
    );
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    let rgba = buffer[..info.buffer_size()]
        .chunks(samples)
        .flat_map(|p| {
            if samples == 4 {
                [p[0], p[1], p[2], p[3]]
            } else {
                [p[0], p[0], p[0], p[1]]
            }
        })
        .collect();
    (info.width, info.height, rgba)
}

fn near_white(p: &[u8]) -> bool {
    let (min, max) = (p[..3].iter().min().unwrap(), p[..3].iter().max().unwrap());
    p[3] > 0 && *min >= 235 && max - min <= 20
}

/// How many near-white, not transparent pixels the border reaches through such pixels and
/// transparent ones.
fn border_white(width: u32, height: u32, rgba: &[u8]) -> usize {
    let (w, h) = (width as usize, height as usize);
    let pixel = |x: usize, y: usize| &rgba[(y * w + x) * 4..(y * w + x) * 4 + 4];
    let mut seen = vec![false; w * h];
    let mut queue = VecDeque::new();
    let mut found = 0;
    let push = |x: usize, y: usize, seen: &mut Vec<bool>, queue: &mut VecDeque<_>| {
        let p = pixel(x, y);
        if !seen[y * w + x] && (p[3] == 0 || near_white(p)) {
            seen[y * w + x] = true;
            queue.push_back((x, y));
        }
    };
    for x in 0..w {
        push(x, 0, &mut seen, &mut queue);
        push(x, h - 1, &mut seen, &mut queue);
    }
    for y in 0..h {
        push(0, y, &mut seen, &mut queue);
        push(w - 1, y, &mut seen, &mut queue);
    }
    while let Some((x, y)) = queue.pop_front() {
        if near_white(pixel(x, y)) {
            found += 1;
        }
        let around = [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ];
        for (nx, ny) in around {
            if nx < w && ny < h {
                push(nx, ny, &mut seen, &mut queue);
            }
        }
    }
    found
}

fn picture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("github_page/images")
        .join(format!("{name}.png"))
}

// covers: REQ-144
#[test]
fn every_page_picture_is_a_png_with_a_transparent_background() {
    for name in PICTURES {
        let path = picture(name);
        let (width, height, rgba) = decode(&path);
        assert!(
            width <= 800 && width > 100 && height > 100,
            "{name}: {width}x{height}"
        );
        // Alpha is really used: the background around the picture is transparent.
        let transparent = rgba.chunks(4).filter(|p| p[3] == 0).count();
        assert!(
            transparent * 10 > rgba.len() / 4,
            "{name}: only {transparent} transparent pixels"
        );
        assert_eq!(border_white(width, height, &rgba), 0, "{name}");
        // The corners are background.
        for (x, y) in [
            (0, 0),
            (width - 1, 0),
            (0, height - 1),
            (width - 1, height - 1),
        ] {
            let at = ((y * width + x) * 4) as usize;
            assert_eq!(rgba[at + 3], 0, "{name} corner {x},{y}");
        }
    }
}

// covers: REQ-144
#[test]
fn the_pictures_stay_small_and_the_originals_are_kept() {
    let mut total = 0;
    for name in PICTURES {
        let size = std::fs::metadata(picture(name)).unwrap().len();
        assert!(size <= 300 * 1024, "{name}: {size} bytes");
        total += size;
    }
    assert!(total <= 1500 * 1024, "{total} bytes");
    // The sources are not changed by the conversion, and the splash is not a page picture.
    for name in PICTURES.iter().chain(&["splash_screen"]) {
        let original =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/images/{name}.png"));
        assert!(original.is_file(), "{name}");
    }
    assert!(!picture("splash_screen").exists());
}

#[test]
fn the_white_check_finds_white_that_touches_the_border() {
    // 3 x 3: an opaque white border ring around a transparent centre.
    let mut rgba = vec![255u8; 3 * 3 * 4];
    rgba[(4 * 4)..(4 * 4) + 4].copy_from_slice(&[10, 10, 10, 0]);
    assert_eq!(border_white(3, 3, &rgba), 8);
    // A white pixel fenced by dark ones does not touch the border.
    let mut inner = vec![0u8; 5 * 5 * 4];
    for pixel in inner.chunks_mut(4) {
        pixel.copy_from_slice(&[0, 0, 0, 255]);
    }
    let centre = (2 * 5 + 2) * 4;
    inner[centre..centre + 4].copy_from_slice(&[255, 255, 255, 255]);
    assert_eq!(border_white(5, 5, &inner), 0);
}
