//! Card pictures are JPEG (YGOPRODeck's renders and originals) and PNG (the made-up scene, a person's own art), and the
//! kit decodes both with Skia's own codecs, so no second image library comes in. Set `NEUE_PICTURE_CHECK` to a file to
//! decode it too (a real render, kept out of the repository).

use skia_safe::{AlphaType, ColorType, Data, EncodedImageFormat, ImageInfo, images, surfaces};

fn decoded(bytes: &[u8]) -> (i32, i32) {
    let image = images::deferred_from_encoded_data(Data::new_copy(bytes), None).expect("Skia decodes it");
    (image.width(), image.height())
}

#[test]
fn skia_decodes_the_jpeg_and_png_it_encodes() {
    let info = ImageInfo::new((268, 391), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(skia_safe::Color::from_rgb(196, 112, 62));
    let image = surface.image_snapshot();
    for format in [EncodedImageFormat::JPEG, EncodedImageFormat::PNG] {
        let encoded = image.encode(None, format, 90).unwrap_or_else(|| panic!("Skia encodes {format:?}"));
        assert_eq!(decoded(encoded.as_bytes()), (268, 391), "{format:?}");
    }
}

#[test]
fn a_picture_named_by_the_environment_decodes() {
    let Ok(path) = std::env::var("NEUE_PICTURE_CHECK") else { return };
    let bytes = std::fs::read(&path).expect("the picture");
    let (width, height) = decoded(&bytes);
    let image = images::deferred_from_encoded_data(Data::new_copy(&bytes), None).expect("decoded");
    let raster = image.make_raster_image(None, None).expect("its pixels");
    println!("{path}: {width} x {height}, raster {} x {}", raster.width(), raster.height());
    assert!(width > 0 && height > 0);
}
