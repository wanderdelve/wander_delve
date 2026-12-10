//! Screenshots for problem reports: the world's view, made small enough to send, as a JPEG.

/// The widest a screenshot is sent, and its JPEG quality.
pub const WIDEST: u32 = 1280;
const QUALITY: u8 = 80;

/// `picture` as a JPEG, scaled down to [`WIDEST`] pixels across if it's wider.
pub fn jpeg(picture: &image::RgbaImage) -> Vec<u8> {
    let rgb = image::DynamicImage::ImageRgba8(picture.clone()).into_rgb8();
    let rgb = if rgb.width() > WIDEST {
        let height = (u64::from(rgb.height()) * u64::from(WIDEST) / u64::from(rgb.width())).max(1) as u32;
        image::imageops::resize(&rgb, WIDEST, height, image::imageops::FilterType::Triangle)
    } else {
        rgb
    };
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY);
    rgb.write_with_encoder(encoder)
        .expect("a picture in memory encodes");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_picture_is_scaled_down_and_made_a_jpeg() {
        let wide = image::RgbaImage::from_pixel(2560, 1440, image::Rgba([40, 90, 200, 255]));
        let bytes = jpeg(&wide);
        assert!(bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        let back = image::load_from_memory(&bytes).unwrap();
        assert_eq!((back.width(), back.height()), (1280, 720));

        let small = image::RgbaImage::from_pixel(640, 360, image::Rgba([0, 0, 0, 255]));
        let back = image::load_from_memory(&jpeg(&small)).unwrap();
        assert_eq!(back.width(), 640);
    }
}
