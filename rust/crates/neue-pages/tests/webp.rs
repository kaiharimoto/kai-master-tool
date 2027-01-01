//! WebP, the kind of picture most sites give and today's app keeps as it came: the Skia built here reads none, and the app does (B1588).
//! The files are made up, red on the left and blue on the right.

use neue_pages::faces;
use skia_safe::{Color, Data, Image};

const SIZE: (i32, i32) = (400, 200);

/// Each by its name, its file, and how much there is of its right half.
const KINDS: [(&str, &[u8], u8); 5] = [
    ("lossy", include_bytes!("answers/webp/lossy.webp"), 255),
    ("lossless", include_bytes!("answers/webp/lossless.webp"), 255),
    ("lossy, half seen through", include_bytes!("answers/webp/lossy-alpha.webp"), 128),
    ("lossless, half seen through", include_bytes!("answers/webp/lossless-alpha.webp"), 128),
    // Green comes after it, and is not what is shown.
    ("one that moves", include_bytes!("answers/webp/moves.webp"), 255),
];

fn near(is: Color, was: Color) -> bool {
    let apart = |a: u8, b: u8| a.abs_diff(b) <= 6;
    apart(is.r(), was.r()) && apart(is.g(), was.g()) && apart(is.b(), was.b()) && apart(is.a(), was.a())
}

#[test]
fn every_kind_of_it_is_read_whole_and_its_size_off_its_head() {
    for (name, file, much) in KINDS {
        assert!(
            Image::from_encoded(Data::new_copy(file)).is_none(),
            "{name}: Skia reads it here, and nothing else need"
        );
        assert_eq!(faces::size(file), Some(SIZE), "{name}");
        let image = faces::pixels(file).unwrap_or_else(|| panic!("{name} does not read"));
        assert_eq!((image.width(), image.height()), SIZE, "{name}");
        let pixels = image.peek_pixels().expect("its pixels");
        let (left, right) = (pixels.get_color((40, 100)), pixels.get_color((360, 100)));
        assert!(near(left, Color::RED), "{name}: {left:?}");
        assert!(near(right, Color::from_argb(much, 0, 0, 255)), "{name}: {right:?}");
        // Drawn over white, what is half seen through is half as blue.
        let mut paper = skia_safe::surfaces::raster_n32_premul(SIZE).expect("a surface");
        paper.canvas().clear(Color::WHITE);
        paper.canvas().draw_image(&image, (0, 0), None);
        let shown = paper.peek_pixels().expect("its pixels").get_color((360, 100));
        assert!(near(shown, Color::from_rgb(255 - much, 255 - much, 255)), "{name}: {shown:?}");
    }
}

/// A file is known by its first bytes, and one that says it is far larger than it could be is refused before any of it is made.
#[test]
fn it_is_known_by_its_head_and_never_larger_than_its_file_could_be() {
    let good = KINDS[1].1;
    assert!(faces::pixels(&good[..20]).is_none() && faces::pixels(b"RIFF\0\0\0\0WAVEfmt ").is_none());
    assert!(faces::size(b"RIFF").is_none() && faces::pixels(&[]).is_none());
    // Its fourteen bits of each side, all set: 16,384 by 16,384 in 54 bytes.
    let mut vast = good.to_vec();
    vast[21..24].copy_from_slice(&[0xff; 3]);
    vast[24] |= 0x0f;
    assert_eq!(faces::size(&vast), Some((16_384, 16_384)));
    assert!(faces::pixels(&vast).is_none());
}

/// One that says its size in two ways is no picture, whether it moves or not and whatever stands beside its colours.
#[test]
fn one_that_says_its_size_in_two_ways_is_refused() {
    let part = |name: &[u8], holds: &[u8]| {
        let long = u32::try_from(holds.len()).expect("short").to_le_bytes();
        let mut out = [name, &long, holds].concat();
        out.resize(out.len() + holds.len() % 2, 0);
        out
    };
    let three = |n: u32| n.to_le_bytes()[..3].to_vec();
    let file = |parts: &[Vec<u8>]| {
        let all = parts.concat();
        let long = u32::try_from(all.len() + 4).expect("short").to_le_bytes();
        [b"RIFF".as_slice(), &long, b"WEBP", &all].concat()
    };
    let head =
        |flags: u8, (w, h): (u32, u32)| part(b"VP8X", &[vec![flags, 0, 0, 0], three(w - 1), three(h - 1)].concat());
    // The colours alone of the two still ones, each 400 by 200.
    let (lossy, lossless) = (KINDS[0].1[20..].to_vec(), KINDS[1].1[20..].to_vec());
    let much = part(b"ALPH", &vec![0x80; 80_001]);
    let moves = part(b"ANIM", &[0; 6]);
    for (name, colours) in [(b"VP8 ", &lossy), (b"VP8L", &lossless)] {
        for beside in [Vec::new(), much.clone()] {
            let still = |size| file(&[head(0x10, size), beside.clone(), part(name, colours)]);
            let one = |canvas, (w, h): (u32, u32), x: u32| {
                let place = [three(x), three(0), three(w - 1), three(h - 1), vec![0; 4]].concat();
                let inside = [place, beside.clone(), part(name, colours)].concat();
                file(&[head(0x12, canvas), moves.clone(), part(b"ANMF", &inside)])
            };
            let shown = |file: &[u8]| faces::pixels(file).map(|image| (image.width(), image.height()));
            assert_eq!(shown(&still((400, 200))), Some((400, 200)));
            assert_eq!(shown(&one((400, 200), (400, 200), 0)), Some((400, 200)));
            for other in [(1, 1), (399, 200), (400, 201), (4_000, 2_000)] {
                assert_eq!(shown(&still(other)), None, "{other:?}");
                assert_eq!(faces::size(&still(other)), None, "{other:?}");
                assert_eq!(shown(&one((4_000, 2_000), other, 0)), None, "{other:?}");
            }
            // One smaller than the whole lies where it says, with nothing round it; one that would lie past its edge does not.
            let part_of = one((500, 200), (400, 200), 50);
            let image = faces::pixels(&part_of).expect("a part of it");
            let pixels = image.peek_pixels().expect("its pixels");
            assert_eq!((image.width(), pixels.get_color((40, 100)).a()), (500, 0));
            assert!(pixels.get_color((140, 100)).r() > 100 && pixels.get_color((460, 100)).b() > 100);
            assert_eq!(shown(&one((500, 200), (400, 200), 51)), None);
        }
    }
}

/// Its reader holds more of a point than Skia does, so a WebP may have fewer of them than another picture, however large its file.
#[test]
fn a_large_file_of_it_may_not_hold_as_much_as_another_kind() {
    // All of one colour: each of its five codes has one word, which then takes no room at all.
    let plain = |side: u32| {
        let mut bits = u64::from(side - 1) | u64::from(side - 1) << 14;
        let mut at = 28 + 1 + 3 + 3;
        for word in [1, 1, 1, 1, 0] {
            bits |= (0b0001 | word << 3) << at;
            at += 4;
        }
        let holds = [&[0x2f], &bits.to_le_bytes()[..]].concat();
        let mut file = [b"RIFF\0\0\0\0WEBPVP8L\x09\0\0\0".as_slice(), &holds, &[0]].concat();
        file.resize(4_000_000, 0);
        file
    };
    let small = faces::pixels(&plain(300)).expect("it reads");
    let its = small.peek_pixels().expect("its pixels").get_color((299, 299));
    assert_eq!((small.width(), its), (300, Color::from_rgb(1, 1, 1)));
    assert_eq!(faces::size(&plain(9_000)), Some((9_000, 9_000)));
    assert!(faces::pixels(&plain(9_000)).is_none());
}
