use image::DynamicImage;

fn read_u16(bytes: &[u8], offset: usize, little_endian: bool) -> Option<u16> {
    let slice: [u8; 2] = bytes.get(offset..offset + 2)?.try_into().ok()?;
    Some(if little_endian {
        u16::from_le_bytes(slice)
    } else {
        u16::from_be_bytes(slice)
    })
}

fn read_u32(bytes: &[u8], offset: usize, little_endian: bool) -> Option<u32> {
    let slice: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
    Some(if little_endian {
        u32::from_le_bytes(slice)
    } else {
        u32::from_be_bytes(slice)
    })
}

fn parse_tiff_orientation(tiff: &[u8]) -> Option<u8> {
    if tiff.len() < 8 {
        return None;
    }
    let little_endian = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    if read_u16(tiff, 2, little_endian)? != 42 {
        return None;
    }
    let ifd0_offset = read_u32(tiff, 4, little_endian)? as usize;
    let entry_count = read_u16(tiff, ifd0_offset, little_endian)? as usize;
    let entries_start = ifd0_offset.checked_add(2)?;
    for index in 0..entry_count {
        let entry_offset = entries_start.checked_add(index.checked_mul(12)?)?;
        if entry_offset.checked_add(12)? > tiff.len() {
            return None;
        }
        let tag = read_u16(tiff, entry_offset, little_endian)?;
        if tag != 0x0112 {
            continue;
        }
        let field_type = read_u16(tiff, entry_offset + 2, little_endian)?;
        let count = read_u32(tiff, entry_offset + 4, little_endian)?;
        if field_type == 3 && count == 1 {
            let value = read_u16(tiff, entry_offset + 8, little_endian)?;
            if (1..=8).contains(&value) {
                return Some(value as u8);
            }
        }
        return None;
    }
    None
}

pub fn read_jpeg_orientation(data: &[u8]) -> Option<u8> {
    if data.len() < 2 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    let mut offset = 2usize;
    while offset < data.len() {
        if data[offset] != 0xFF {
            return None;
        }
        while offset < data.len() && data[offset] == 0xFF {
            offset += 1;
        }
        if offset >= data.len() {
            return None;
        }
        let marker = data[offset];
        offset += 1;
        if marker == 0x00 || marker == 0xDA || marker == 0xD9 {
            return None;
        }
        if matches!(marker, 0x01 | 0xD0..=0xD8) {
            continue;
        }
        if offset + 2 > data.len() {
            return None;
        }
        let seg_len = u16::from_be_bytes([data[offset], data[offset + 1]]) as usize;
        let next = offset.checked_add(seg_len)?;
        if seg_len < 2 || next > data.len() {
            return None;
        }
        if marker == 0xE1 {
            let payload = &data[offset + 2..next];
            if let Some(tiff) = payload.strip_prefix(b"Exif\0\0") {
                if let Some(orientation) = parse_tiff_orientation(tiff) {
                    return Some(orientation);
                }
            }
        }
        offset = next;
    }
    None
}

pub fn inject_jpeg_orientation(jpeg: &[u8], orientation: u8) -> Option<Vec<u8>> {
    if jpeg.len() < 2 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
        return None;
    }
    if !(2..=8).contains(&orientation) {
        return Some(jpeg.to_vec());
    }
    let mut insert_at = 2usize;
    if jpeg.len() >= 6 && jpeg[2] == 0xFF && jpeg[3] == 0xE0 {
        let seg_len = u16::from_be_bytes([jpeg[4], jpeg[5]]) as usize;
        if seg_len >= 2 {
            if let Some(after_app0) = 4usize.checked_add(seg_len) {
                if after_app0 <= jpeg.len() {
                    insert_at = after_app0;
                }
            }
        }
    }
    let app1: [u8; 36] = [
        0xFF, 0xE1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0x00, 0x00, b'M', b'M', 0x00, 0x2A, 0x00,
        0x00, 0x00, 0x08, 0x00, 0x01, 0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00,
        orientation, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let mut out = Vec::with_capacity(jpeg.len() + app1.len());
    out.extend_from_slice(&jpeg[..insert_at]);
    out.extend_from_slice(&app1);
    out.extend_from_slice(&jpeg[insert_at..]);
    Some(out)
}

pub fn apply_orientation(image: DynamicImage, orientation: u8) -> DynamicImage {
    match orientation {
        2 => image.fliph(),
        3 => image.rotate180(),
        4 => image.flipv(),
        5 => image.rotate90().fliph(),
        6 => image.rotate90(),
        7 => image.rotate270().fliph(),
        8 => image.rotate270(),
        _ => image,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use image::metadata::Orientation;
    use image::{ImageDecoder, ImageReader, Rgb, RgbImage};
    use std::io::Cursor;

    pub fn jpeg_with_orientation(img: &RgbImage, quality: u8, orientation: u8) -> Vec<u8> {
        let mut raw = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut raw, quality);
        DynamicImage::ImageRgb8(img.clone())
            .write_with_encoder(encoder)
            .unwrap();
        inject_jpeg_orientation(&raw, orientation).unwrap()
    }

    fn jpeg_with_little_endian_exif_and_bloat(img: &RgbImage, orientation: u8) -> Vec<u8> {
        let mut raw = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut raw, 95);
        DynamicImage::ImageRgb8(img.clone())
            .write_with_encoder(encoder)
            .unwrap();
        let mut payload = Vec::new();
        payload.extend_from_slice(b"Exif\0\0");
        payload.extend_from_slice(b"II");
        payload.extend_from_slice(&42u16.to_le_bytes());
        payload.extend_from_slice(&8u32.to_le_bytes());
        payload.extend_from_slice(&2u16.to_le_bytes());
        payload.extend_from_slice(&0x010Fu16.to_le_bytes());
        payload.extend_from_slice(&2u16.to_le_bytes());
        payload.extend_from_slice(&4u32.to_le_bytes());
        payload.extend_from_slice(b"CAM\0");
        payload.extend_from_slice(&0x0112u16.to_le_bytes());
        payload.extend_from_slice(&3u16.to_le_bytes());
        payload.extend_from_slice(&1u32.to_le_bytes());
        payload.extend_from_slice(&(orientation as u16).to_le_bytes());
        payload.extend_from_slice(&0u16.to_le_bytes());
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend(std::iter::repeat_n(0xAAu8, 4096));

        let seg_len = (2 + payload.len()) as u16;
        let mut out = Vec::with_capacity(raw.len() + 2 + seg_len as usize);
        out.extend_from_slice(&raw[..2]);
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&seg_len.to_be_bytes());
        out.extend_from_slice(&payload);
        out.extend_from_slice(&raw[2..]);
        out
    }

    fn asymmetric_rgb(w: u32, h: u32) -> RgbImage {
        let mut img = RgbImage::from_pixel(w, h, Rgb([120, 120, 120]));
        for y in 0..h {
            for x in 0..w {
                let color = if x < w / 2 && y < h / 2 {
                    Rgb([240, 20, 20])
                } else if x >= w / 2 && y < h / 2 {
                    Rgb([20, 240, 20])
                } else if x < w / 2 {
                    Rgb([20, 20, 240])
                } else {
                    Rgb([240, 240, 20])
                };
                img.put_pixel(x, y, color);
            }
        }
        img
    }

    #[test]
    fn reads_and_injects_minimal_exif_orientation_for_all_values() {
        let img = asymmetric_rgb(32, 16);
        let mut plain = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut plain, 85);
        DynamicImage::ImageRgb8(img.clone())
            .write_with_encoder(encoder)
            .unwrap();
        assert_eq!(read_jpeg_orientation(&plain), None);
        assert_eq!(inject_jpeg_orientation(&plain, 1).unwrap(), plain);

        for orientation in 2..=8u8 {
            let injected = inject_jpeg_orientation(&plain, orientation).unwrap();
            assert_eq!(injected.len(), plain.len() + 36);
            assert_eq!(read_jpeg_orientation(&injected), Some(orientation));

            let mut decoder = ImageReader::new(Cursor::new(&injected))
                .with_guessed_format()
                .unwrap()
                .into_decoder()
                .unwrap();
            assert_eq!(
                decoder.orientation().unwrap(),
                Orientation::from_exif(orientation).unwrap()
            );

            let le_exif = jpeg_with_little_endian_exif_and_bloat(&img, orientation);
            assert_eq!(read_jpeg_orientation(&le_exif), Some(orientation));
        }
    }

    #[test]
    fn apply_orientation_matches_image_crate_for_all_orientations() {
        let source = DynamicImage::ImageRgb8(asymmetric_rgb(12, 8));
        for orientation in 1..=8u8 {
            let actual = apply_orientation(source.clone(), orientation).to_rgb8();
            let mut expected = source.clone();
            expected.apply_orientation(Orientation::from_exif(orientation).unwrap());
            assert_eq!(actual, expected.to_rgb8(), "orientation {orientation}");
        }
    }
}
