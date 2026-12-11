use crate::domain::compression::CompressionResult;
use crate::error::{AppError, AppResult};
use crate::i18n::compression;
use image::ImageFormat;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const PNG_TEXT_KEYWORD: &[u8] = b"LubanPNG";
const PNG_TEXT_VALUE: &[u8] = b"v1";
const MARKER_PREFIX: &[u8] = b"lubanpng:";
const MARKER_VALUE: &[u8] = b"lubanpng:v1";
const WEBP_XMP_PAYLOAD: &[u8] = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/" dc:creator="lubanpng:v1"/></rdf:RDF></x:xmpmeta>"#;
const AVIF_MARKER_UUID: &[u8; 16] = b"lubanpng-marker1";

pub fn has_marker(data: &[u8], format: ImageFormat) -> bool {
    match format {
        ImageFormat::Png => has_png_marker(data),
        ImageFormat::Jpeg => has_jpeg_marker(data),
        ImageFormat::WebP => has_webp_marker(data),
        ImageFormat::Gif => has_gif_marker(data),
        ImageFormat::Avif => has_avif_marker(data),
        _ => false,
    }
}

pub fn embed_marker(data: &[u8], format: ImageFormat) -> AppResult<Vec<u8>> {
    let embedded = match format {
        ImageFormat::Png => embed_png_marker(data),
        ImageFormat::Jpeg => embed_jpeg_marker(data),
        ImageFormat::WebP => embed_webp_marker(data),
        ImageFormat::Gif => embed_gif_marker(data),
        ImageFormat::Avif => embed_avif_marker(data),
        _ => Some(data.to_vec()),
    };
    embedded.ok_or_else(|| AppError::compression(compression::marker_embed(format!("{:?}", format))))
}

pub fn finalize_same_format(
    input: &[u8],
    format: ImageFormat,
    candidate: Vec<u8>,
) -> AppResult<CompressionResult> {
    if candidate.len() >= input.len() {
        return Ok(CompressionResult::new(input.to_vec(), format));
    }
    let marked = embed_marker(&candidate, format)?;
    if marked.len() < input.len() {
        Ok(CompressionResult::new(marked, format))
    } else {
        Ok(CompressionResult::new(input.to_vec(), format))
    }
}

fn crc32_ieee(parts: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for part in parts {
        for &byte in *part {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
    }
    !crc
}

fn has_png_marker(data: &[u8]) -> bool {
    if data.len() < PNG_SIGNATURE.len() || &data[..8] != PNG_SIGNATURE {
        return false;
    }
    let mut offset = 8usize;
    while offset + 12 <= data.len() {
        let len = u32::from_be_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        let chunk_type = &data[offset + 4..offset + 8];
        let data_start = offset + 8;
        let Some(data_end) = data_start.checked_add(len) else {
            return false;
        };
        let Some(next) = data_end.checked_add(4) else {
            return false;
        };
        if next > data.len() {
            return false;
        }
        if chunk_type == b"tEXt" {
            let payload = &data[data_start..data_end];
            if let Some(sep) = payload.iter().position(|&b| b == 0) {
                if &payload[..sep] == PNG_TEXT_KEYWORD && payload[sep + 1..].starts_with(b"v") {
                    return true;
                }
            }
        }
        if chunk_type == b"IEND" {
            return false;
        }
        offset = next;
    }
    false
}

fn embed_png_marker(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < PNG_SIGNATURE.len() || &data[..8] != PNG_SIGNATURE {
        return None;
    }
    if has_png_marker(data) {
        return Some(data.to_vec());
    }
    let mut offset = 8usize;
    while offset + 12 <= data.len() {
        let len = u32::from_be_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        let chunk_type = &data[offset + 4..offset + 8];
        let data_start = offset + 8;
        let data_end = data_start.checked_add(len)?;
        let next = data_end.checked_add(4)?;
        if next > data.len() {
            return None;
        }
        if chunk_type == b"IEND" {
            let mut payload = Vec::with_capacity(PNG_TEXT_KEYWORD.len() + 1 + PNG_TEXT_VALUE.len());
            payload.extend_from_slice(PNG_TEXT_KEYWORD);
            payload.push(0);
            payload.extend_from_slice(PNG_TEXT_VALUE);
            let crc = crc32_ieee(&[b"tEXt", &payload]);

            let mut out = Vec::with_capacity(data.len() + 12 + payload.len());
            out.extend_from_slice(&data[..offset]);
            out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            out.extend_from_slice(b"tEXt");
            out.extend_from_slice(&payload);
            out.extend_from_slice(&crc.to_be_bytes());
            out.extend_from_slice(&data[offset..]);
            return Some(out);
        }
        offset = next;
    }
    None
}

fn has_jpeg_marker(data: &[u8]) -> bool {
    if data.len() < 2 || data[0] != 0xFF || data[1] != 0xD8 {
        return false;
    }
    let mut offset = 2usize;
    while offset < data.len() {
        if data[offset] != 0xFF {
            return false;
        }
        while offset < data.len() && data[offset] == 0xFF {
            offset += 1;
        }
        if offset >= data.len() {
            return false;
        }
        let marker = data[offset];
        offset += 1;
        if marker == 0x00 || marker == 0xDA || marker == 0xD9 {
            return false;
        }
        if matches!(marker, 0x01 | 0xD0..=0xD8) {
            continue;
        }
        if offset + 2 > data.len() {
            return false;
        }
        let seg_len = u16::from_be_bytes([data[offset], data[offset + 1]]) as usize;
        let Some(next) = offset.checked_add(seg_len) else {
            return false;
        };
        if seg_len < 2 || next > data.len() {
            return false;
        }
        if marker == 0xFE {
            let payload = &data[offset + 2..next];
            if payload.starts_with(MARKER_PREFIX) {
                return true;
            }
        }
        offset = next;
    }
    false
}

fn embed_jpeg_marker(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 2 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    if has_jpeg_marker(data) {
        return Some(data.to_vec());
    }
    let mut offset = 2usize;
    while offset < data.len() {
        let marker_start = offset;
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
        if marker == 0xDA {
            let seg_len = u16::try_from(2 + MARKER_VALUE.len()).ok()?;
            let mut out = Vec::with_capacity(data.len() + 4 + MARKER_VALUE.len());
            out.extend_from_slice(&data[..marker_start]);
            out.extend_from_slice(&[0xFF, 0xFE]);
            out.extend_from_slice(&seg_len.to_be_bytes());
            out.extend_from_slice(MARKER_VALUE);
            out.extend_from_slice(&data[marker_start..]);
            return Some(out);
        }
        if marker == 0x00 || marker == 0xD9 {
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
        offset = next;
    }
    None
}

fn parse_webp_chunks(data: &[u8]) -> Option<Vec<([u8; 4], &[u8])>> {
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return None;
    }
    let riff_size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let riff_end = 8usize.checked_add(riff_size)?.min(data.len());
    let mut chunks = Vec::new();
    let mut offset = 12usize;
    while offset + 8 <= riff_end {
        let mut fourcc = [0u8; 4];
        fourcc.copy_from_slice(&data[offset..offset + 4]);
        let size = u32::from_le_bytes([
            data[offset + 4],
            data[offset + 5],
            data[offset + 6],
            data[offset + 7],
        ]) as usize;
        let payload_start = offset + 8;
        let payload_end = payload_start.checked_add(size)?;
        if payload_end > riff_end {
            return None;
        }
        chunks.push((fourcc, &data[payload_start..payload_end]));
        let padded = payload_end.checked_add(size & 1)?;
        offset = padded.min(riff_end);
    }
    Some(chunks)
}

fn has_webp_marker(data: &[u8]) -> bool {
    let Some(chunks) = parse_webp_chunks(data) else {
        return false;
    };
    chunks.iter().any(|(fourcc, payload)| {
        fourcc == b"XMP "
            && payload
                .windows(MARKER_PREFIX.len())
                .any(|window| window == MARKER_PREFIX)
    })
}

fn vp8_dimensions(payload: &[u8]) -> Option<(u32, u32)> {
    if payload.len() < 10 {
        return None;
    }
    if (payload[0] & 1) != 0 || &payload[3..6] != &[0x9D, 0x01, 0x2A] {
        return None;
    }
    let width = u32::from(u16::from_le_bytes([payload[6], payload[7]]) & 0x3FFF);
    let height = u32::from(u16::from_le_bytes([payload[8], payload[9]]) & 0x3FFF);
    (width > 0 && height > 0).then_some((width, height))
}

fn vp8l_info(payload: &[u8]) -> Option<(u32, u32, bool)> {
    if payload.len() < 5 || payload[0] != 0x2F {
        return None;
    }
    let bits = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
    let width = (bits & 0x3FFF) + 1;
    let height = ((bits >> 14) & 0x3FFF) + 1;
    let has_alpha = ((bits >> 28) & 1) != 0;
    Some((width, height, has_alpha))
}

fn push_riff_chunk(out: &mut Vec<u8>, fourcc: &[u8; 4], payload: &[u8]) -> Option<()> {
    let len = u32::try_from(payload.len()).ok()?;
    out.extend_from_slice(fourcc);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() & 1 == 1 {
        out.push(0);
    }
    Some(())
}

fn embed_webp_marker(data: &[u8]) -> Option<Vec<u8>> {
    if has_webp_marker(data) {
        return Some(data.to_vec());
    }
    let chunks = parse_webp_chunks(data)?;
    if chunks.is_empty() {
        return None;
    }

    let vp8x_payload = if let Some((_, existing)) = chunks
        .iter()
        .find(|(fourcc, payload)| fourcc == b"VP8X" && payload.len() == 10)
    {
        let mut vp8x = [0u8; 10];
        vp8x.copy_from_slice(existing);
        vp8x[0] |= 0x04;
        vp8x
    } else {
        let (width, height, vp8l_alpha) = if let Some((_, payload)) =
            chunks.iter().find(|(fourcc, _)| fourcc == b"VP8 ")
        {
            let (w, h) = vp8_dimensions(payload)?;
            (w, h, false)
        } else if let Some((_, payload)) = chunks.iter().find(|(fourcc, _)| fourcc == b"VP8L") {
            vp8l_info(payload)?
        } else {
            return None;
        };

        let mut flags = 0x04u8;
        if vp8l_alpha || chunks.iter().any(|(fourcc, _)| fourcc == b"ALPH") {
            flags |= 0x10;
        }
        if chunks.iter().any(|(fourcc, _)| fourcc == b"ANIM") {
            flags |= 0x02;
        }
        if chunks.iter().any(|(fourcc, _)| fourcc == b"EXIF") {
            flags |= 0x08;
        }
        if chunks.iter().any(|(fourcc, _)| fourcc == b"ICCP") {
            flags |= 0x20;
        }

        let wm1 = width.checked_sub(1)?;
        let hm1 = height.checked_sub(1)?;
        if wm1 > 0x00FF_FFFF || hm1 > 0x00FF_FFFF {
            return None;
        }
        [
            flags,
            0,
            0,
            0,
            (wm1 & 0xFF) as u8,
            ((wm1 >> 8) & 0xFF) as u8,
            ((wm1 >> 16) & 0xFF) as u8,
            (hm1 & 0xFF) as u8,
            ((hm1 >> 8) & 0xFF) as u8,
            ((hm1 >> 16) & 0xFF) as u8,
        ]
    };

    let mut out = Vec::with_capacity(data.len() + 32 + WEBP_XMP_PAYLOAD.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(b"WEBP");
    push_riff_chunk(&mut out, b"VP8X", &vp8x_payload)?;
    for (fourcc, payload) in &chunks {
        if fourcc == b"VP8X" || fourcc == b"XMP " {
            continue;
        }
        push_riff_chunk(&mut out, fourcc, payload)?;
    }
    push_riff_chunk(&mut out, b"XMP ", WEBP_XMP_PAYLOAD)?;
    let riff_size = u32::try_from(out.len().checked_sub(8)?).ok()?;
    out[4..8].copy_from_slice(&riff_size.to_le_bytes());
    Some(out)
}

fn skip_gif_sub_blocks(data: &[u8], mut offset: usize) -> Option<usize> {
    loop {
        if offset >= data.len() {
            return None;
        }
        let size = data[offset] as usize;
        offset += 1;
        if size == 0 {
            return Some(offset);
        }
        offset = offset.checked_add(size)?;
        if offset > data.len() {
            return None;
        }
    }
}

fn read_gif_sub_blocks(data: &[u8], mut offset: usize) -> Option<(Vec<u8>, usize)> {
    let mut content = Vec::new();
    loop {
        if offset >= data.len() {
            return None;
        }
        let size = data[offset] as usize;
        offset += 1;
        if size == 0 {
            return Some((content, offset));
        }
        let end = offset.checked_add(size)?;
        if end > data.len() {
            return None;
        }
        content.extend_from_slice(&data[offset..end]);
        offset = end;
    }
}

fn scan_gif(data: &[u8]) -> Option<(bool, Option<usize>)> {
    if data.len() < 13 || (&data[..6] != b"GIF87a" && &data[..6] != b"GIF89a") {
        return None;
    }
    let packed = data[10];
    let mut offset = 13usize;
    if (packed & 0x80) != 0 {
        let gct_size = 3usize << ((packed & 0x07) + 1);
        offset = offset.checked_add(gct_size)?;
        if offset > data.len() {
            return None;
        }
    }
    let mut found = false;
    while offset < data.len() {
        match data[offset] {
            0x3B => return Some((found, Some(offset))),
            0x2C => {
                if offset + 10 > data.len() {
                    return None;
                }
                let img_packed = data[offset + 9];
                offset += 10;
                if (img_packed & 0x80) != 0 {
                    let lct_size = 3usize << ((img_packed & 0x07) + 1);
                    offset = offset.checked_add(lct_size)?;
                    if offset > data.len() {
                        return None;
                    }
                }
                if offset >= data.len() {
                    return None;
                }
                offset += 1;
                offset = skip_gif_sub_blocks(data, offset)?;
            }
            0x21 => {
                if offset + 2 > data.len() {
                    return None;
                }
                let label = data[offset + 1];
                offset += 2;
                match label {
                    0xFE => {
                        let (comment, next) = read_gif_sub_blocks(data, offset)?;
                        if comment.starts_with(MARKER_PREFIX) {
                            found = true;
                        }
                        offset = next;
                    }
                    0xFF | 0x01 => {
                        if offset >= data.len() {
                            return None;
                        }
                        let header_size = data[offset] as usize;
                        offset = offset.checked_add(1 + header_size)?;
                        if offset > data.len() {
                            return None;
                        }
                        offset = skip_gif_sub_blocks(data, offset)?;
                    }
                    _ => {
                        offset = skip_gif_sub_blocks(data, offset)?;
                    }
                }
            }
            _ => return None,
        }
    }
    Some((found, None))
}

fn has_gif_marker(data: &[u8]) -> bool {
    scan_gif(data).is_some_and(|(found, _)| found)
}

fn embed_gif_marker(data: &[u8]) -> Option<Vec<u8>> {
    let (found, trailer_offset) = scan_gif(data)?;
    if found {
        return Some(data.to_vec());
    }
    let mut comment_ext = Vec::with_capacity(4 + MARKER_VALUE.len());
    comment_ext.extend_from_slice(&[0x21, 0xFE, MARKER_VALUE.len() as u8]);
    comment_ext.extend_from_slice(MARKER_VALUE);
    comment_ext.push(0x00);

    let mut out = Vec::with_capacity(data.len() + comment_ext.len() + 1);
    match trailer_offset {
        Some(pos) => {
            out.extend_from_slice(&data[..pos]);
            out.extend_from_slice(&comment_ext);
            out.extend_from_slice(&data[pos..]);
        }
        None => {
            out.extend_from_slice(data);
            out.extend_from_slice(&comment_ext);
            out.push(0x3B);
        }
    }
    if &out[..6] == b"GIF87a" {
        out[..6].copy_from_slice(b"GIF89a");
    }
    Some(out)
}

fn scan_isobmff_boxes(data: &[u8]) -> Option<(bool, Option<usize>)> {
    if data.len() < 12 || &data[4..8] != b"ftyp" {
        return None;
    }
    let mut offset = 0usize;
    let mut found = false;
    let mut zero_sized_last = None;
    while offset < data.len() {
        if offset + 8 > data.len() {
            return None;
        }
        let size32 = u32::from_be_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]);
        let box_type = &data[offset + 4..offset + 8];
        let (header_len, box_size) = if size32 == 0 {
            zero_sized_last = Some(offset);
            (8usize, data.len() - offset)
        } else if size32 == 1 {
            if offset + 16 > data.len() {
                return None;
            }
            let size64 = u64::from_be_bytes(data[offset + 8..offset + 16].try_into().ok()?);
            if size64 < 16 {
                return None;
            }
            (16usize, usize::try_from(size64).ok()?)
        } else {
            if size32 < 8 {
                return None;
            }
            (8usize, size32 as usize)
        };
        let end = offset.checked_add(box_size)?;
        if end > data.len() {
            return None;
        }
        if box_type == b"uuid" && header_len + AVIF_MARKER_UUID.len() <= box_size {
            let uuid = &data[offset + header_len..offset + header_len + AVIF_MARKER_UUID.len()];
            let payload = &data[offset + header_len + AVIF_MARKER_UUID.len()..end];
            if uuid == AVIF_MARKER_UUID && payload.starts_with(MARKER_PREFIX) {
                found = true;
            }
        }
        offset = end;
    }
    Some((found, zero_sized_last))
}

fn has_avif_marker(data: &[u8]) -> bool {
    scan_isobmff_boxes(data).is_some_and(|(found, _)| found)
}

fn embed_avif_marker(data: &[u8]) -> Option<Vec<u8>> {
    let (found, zero_sized_last) = scan_isobmff_boxes(data)?;
    if found {
        return Some(data.to_vec());
    }
    let box_len = u32::try_from(8 + AVIF_MARKER_UUID.len() + MARKER_VALUE.len()).ok()?;
    let mut out = Vec::with_capacity(data.len() + box_len as usize);
    out.extend_from_slice(data);
    if let Some(last_offset) = zero_sized_last {
        let last_len = u32::try_from(data.len() - last_offset).ok()?;
        out[last_offset..last_offset + 4].copy_from_slice(&last_len.to_be_bytes());
    }
    out.extend_from_slice(&box_len.to_be_bytes());
    out.extend_from_slice(b"uuid");
    out.extend_from_slice(AVIF_MARKER_UUID);
    out.extend_from_slice(MARKER_VALUE);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::compression::apng::tests::{decode_frames, sample_apng};
    use crate::infrastructure::compression::avif::tests::sample_avif;
    use crate::infrastructure::compression::gif::tests::{decode_gif_frames, sample_animated_gif};
    use crate::infrastructure::compression::webp::tests::{
        sample_animated_webp, sample_lossless_webp,
    };
    use image::{DynamicImage, GenericImageView, RgbaImage};
    use std::io::Cursor;

    fn sample_png(w: u32, h: u32) -> Vec<u8> {
        let mut img = RgbaImage::new(w, h);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = image::Rgba([(x * 7) as u8, (y * 9) as u8, 120, 255]);
        }
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    fn sample_jpeg(w: u32, h: u32) -> Vec<u8> {
        let mut img = image::RgbImage::new(w, h);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = image::Rgb([(x * 5) as u8, (y * 7) as u8, ((x + y) * 3) as u8]);
        }
        let mut out = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
        DynamicImage::ImageRgb8(img)
            .write_with_encoder(encoder)
            .unwrap();
        out
    }

    fn sample_lossy_webp(w: u32, h: u32, with_alpha: bool) -> Vec<u8> {
        let mut img = RgbaImage::new(w, h);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            let alpha = if with_alpha && x < w / 2 { 128 } else { 255 };
            *pixel = image::Rgba([(x * 5) as u8, (y * 7) as u8, 140, alpha]);
        }
        crate::infrastructure::compression::webp::encode_webp_lossy(&img, 80, 4).unwrap()
    }

    fn sample_lossless_alpha_webp(w: u32, h: u32) -> Vec<u8> {
        let mut img = RgbaImage::new(w, h);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            let alpha = if x < w / 2 { 0 } else { 255 };
            *pixel = image::Rgba([(x * 5) as u8, (y * 7) as u8, 140, alpha]);
        }
        crate::infrastructure::compression::webp::encode_webp_lossless(&img).unwrap()
    }

    #[test]
    fn png_and_apng_marker_roundtrip_and_future_version() {
        let png = sample_png(32, 24);
        assert!(!has_marker(&png, ImageFormat::Png));
        let marked = embed_marker(&png, ImageFormat::Png).unwrap();
        assert!(has_marker(&marked, ImageFormat::Png));
        assert_eq!(marked.len(), png.len() + 12 + 11);
        assert_eq!(
            image::load_from_memory(&marked).unwrap().dimensions(),
            (32, 24)
        );
        let decoder = ::png::Decoder::new(Cursor::new(&marked));
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        reader.finish().unwrap();
        assert!(reader
            .info()
            .uncompressed_latin1_text
            .iter()
            .any(|chunk| chunk.keyword == "LubanPNG" && chunk.text == "v1"));
        let parsed_png = img_parts::png::Png::from_bytes(marked.clone().into()).unwrap();
        assert!(parsed_png
            .chunks_by_type(*b"tEXt")
            .any(|chunk| chunk.contents().as_ref() == b"LubanPNG\0v1"));

        let apng = sample_apng(3);
        assert!(!has_marker(&apng, ImageFormat::Png));
        let marked_apng = embed_marker(&apng, ImageFormat::Png).unwrap();
        assert!(has_marker(&marked_apng, ImageFormat::Png));
        assert_eq!(decode_frames(&marked_apng).len(), 3);

        let mut v2 = marked.clone();
        let needle = b"LubanPNG\0v1";
        let pos = v2
            .windows(needle.len())
            .position(|w| w == needle)
            .unwrap();
        v2[pos + 10] = b'2';
        assert!(has_marker(&v2, ImageFormat::Png));
    }

    #[test]
    fn jpeg_marker_roundtrip_ignores_entropy_data() {
        let jpeg = sample_jpeg(48, 32);
        assert!(!has_marker(&jpeg, ImageFormat::Jpeg));
        let marked = embed_marker(&jpeg, ImageFormat::Jpeg).unwrap();
        assert!(has_marker(&marked, ImageFormat::Jpeg));
        assert_eq!(marked.len(), jpeg.len() + 15);
        assert_eq!(
            image::load_from_memory(&marked).unwrap().dimensions(),
            (48, 32)
        );
        let parsed = img_parts::jpeg::Jpeg::from_bytes(marked.clone().into()).unwrap();
        assert!(parsed
            .segments()
            .iter()
            .any(|seg| seg.marker() == 0xFE && seg.contents().as_ref() == b"lubanpng:v1"));

        let mut spoofed = jpeg.clone();
        let eoi = spoofed.len() - 2;
        spoofed.splice(eoi..eoi, [0xFF, 0xFE, 0x00, 0x0D].into_iter().chain(*b"lubanpng:v1"));
        assert!(!has_marker(&spoofed, ImageFormat::Jpeg));
    }

    #[test]
    fn webp_marker_upgrades_simple_and_preserves_extended_and_animated() {
        let simple_lossy = sample_lossy_webp(64, 48, false);
        assert!(!parse_webp_chunks(&simple_lossy)
            .unwrap()
            .iter()
            .any(|(id, _)| id == b"VP8X"));
        assert!(!has_marker(&simple_lossy, ImageFormat::WebP));
        let marked_lossy = embed_marker(&simple_lossy, ImageFormat::WebP).unwrap();
        assert!(has_marker(&marked_lossy, ImageFormat::WebP));
        let chunks = parse_webp_chunks(&marked_lossy).unwrap();
        assert_eq!(chunks[0].0, *b"VP8X");
        assert_eq!(chunks[0].1[0] & 0x04, 0x04);
        assert_eq!(chunks[0].1[0] & 0x10, 0);
        assert_eq!(
            image::load_from_memory(&marked_lossy).unwrap().dimensions(),
            (64, 48)
        );

        let simple_lossless = sample_lossless_webp(40, 30);
        let marked_lossless = embed_marker(&simple_lossless, ImageFormat::WebP).unwrap();
        assert!(has_marker(&marked_lossless, ImageFormat::WebP));
        assert_eq!(
            image::load_from_memory(&marked_lossless)
                .unwrap()
                .dimensions(),
            (40, 30)
        );

        let lossless_alpha = sample_lossless_alpha_webp(36, 28);
        let marked_alpha = embed_marker(&lossless_alpha, ImageFormat::WebP).unwrap();
        assert!(has_marker(&marked_alpha, ImageFormat::WebP));
        let alpha_chunks = parse_webp_chunks(&marked_alpha).unwrap();
        assert_eq!(alpha_chunks[0].0, *b"VP8X");
        assert_eq!(alpha_chunks[0].1[0] & 0x14, 0x14);
        let decoded_alpha = image::load_from_memory(&marked_alpha).unwrap().to_rgba8();
        assert_eq!(decoded_alpha.dimensions(), (36, 28));
        assert_eq!(decoded_alpha.get_pixel(0, 0)[3], 0);
        assert_eq!(decoded_alpha.get_pixel(35, 0)[3], 255);

        let lossy_alpha = sample_lossy_webp(48, 36, true);
        let marked_lossy_alpha = embed_marker(&lossy_alpha, ImageFormat::WebP).unwrap();
        assert!(has_marker(&marked_lossy_alpha, ImageFormat::WebP));
        assert_eq!(
            image::load_from_memory(&marked_lossy_alpha)
                .unwrap()
                .dimensions(),
            (48, 36)
        );

        let animated = sample_animated_webp(3);
        assert!(!has_marker(&animated, ImageFormat::WebP));
        let marked_anim = embed_marker(&animated, ImageFormat::WebP).unwrap();
        assert!(has_marker(&marked_anim, ImageFormat::WebP));
        let anim_chunks = parse_webp_chunks(&marked_anim).unwrap();
        assert_eq!(anim_chunks[0].0, *b"VP8X");
        assert_eq!(anim_chunks[0].1[0] & 0x06, 0x06);
        let decoded_anim = ::webp::AnimDecoder::new(&marked_anim).decode().unwrap();
        assert_eq!(decoded_anim.len(), 3);
        assert_eq!(decoded_anim.loop_count, 0);

        for sample in [&marked_lossy, &marked_lossless, &marked_alpha, &marked_anim] {
            let parsed = img_parts::webp::WebP::from_bytes(sample.clone().into()).unwrap();
            assert_eq!(
                parsed.chunk_by_id(*b"XMP ").unwrap().content(),
                &img_parts::riff::RiffContent::Data(img_parts::Bytes::from_static(WEBP_XMP_PAYLOAD))
            );
        }

        let mut custom_xmp = Vec::new();
        custom_xmp.extend_from_slice(b"RIFF");
        custom_xmp.extend_from_slice(&[0u8; 4]);
        custom_xmp.extend_from_slice(b"WEBP");
        for (id, payload) in parse_webp_chunks(&marked_lossy).unwrap() {
            if id == *b"XMP " {
                push_riff_chunk(&mut custom_xmp, b"XMP ", b"<x:xmpmeta>other</x:xmpmeta>")
                    .unwrap();
            } else {
                push_riff_chunk(&mut custom_xmp, &id, payload).unwrap();
            }
        }
        let riff_len = (custom_xmp.len() - 8) as u32;
        custom_xmp[4..8].copy_from_slice(&riff_len.to_le_bytes());
        assert!(!has_marker(&custom_xmp, ImageFormat::WebP));
        let replaced = embed_marker(&custom_xmp, ImageFormat::WebP).unwrap();
        assert!(has_marker(&replaced, ImageFormat::WebP));
        assert_eq!(
            image::load_from_memory(&replaced).unwrap().dimensions(),
            (64, 48)
        );
    }

    #[test]
    fn gif_marker_roundtrip_upgrades_87a_and_ignores_lzw_bytes() {
        let anim_gif = sample_animated_gif(3);
        assert!(!has_marker(&anim_gif, ImageFormat::Gif));
        let marked = embed_marker(&anim_gif, ImageFormat::Gif).unwrap();
        assert!(has_marker(&marked, ImageFormat::Gif));
        assert_eq!(decode_gif_frames(&marked).len(), 3);

        let mut gif87 = Vec::new();
        gif87.extend_from_slice(b"GIF87a");
        gif87.extend_from_slice(&[1, 0, 1, 0, 0x80, 0, 0]);
        gif87.extend_from_slice(&[0, 0, 0, 255, 255, 255]);
        gif87.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
        gif87.push(2);
        let fake_lzw = b"\x21\xFE\x0Blubanpng:v1\x00";
        gif87.push(fake_lzw.len() as u8);
        gif87.extend_from_slice(fake_lzw);
        gif87.push(0);
        gif87.push(0x3B);
        assert!(!has_marker(&gif87, ImageFormat::Gif));

        let marked87 = embed_marker(&gif87, ImageFormat::Gif).unwrap();
        assert_eq!(&marked87[..6], b"GIF89a");
        assert!(has_marker(&marked87, ImageFormat::Gif));
        assert_eq!(*marked87.last().unwrap(), 0x3B);

        let mut split_comment = gif87[..gif87.len() - 1].to_vec();
        split_comment.extend_from_slice(&[0x21, 0xFE, 5]);
        split_comment.extend_from_slice(b"luban");
        split_comment.push(6);
        split_comment.extend_from_slice(b"png:v1");
        split_comment.push(0x00);
        split_comment.push(0x3B);
        assert!(has_marker(&split_comment, ImageFormat::Gif));
    }

    #[test]
    fn avif_marker_roundtrip_decodes_and_supports_64bit_and_eof_boxes() {
        assert_eq!(
            hex::encode(AVIF_MARKER_UUID),
            "6c7562616e706e672d6d61726b657231"
        );
        let avif = sample_avif(64, 48, 85);
        assert!(!has_marker(&avif, ImageFormat::Avif));
        let marked = embed_marker(&avif, ImageFormat::Avif).unwrap();
        assert!(has_marker(&marked, ImageFormat::Avif));
        assert_eq!(marked.len(), avif.len() + 35);
        assert_eq!(&marked[..avif.len()], avif.as_slice());
        assert_eq!(
            image::load_from_memory(&marked).unwrap().dimensions(),
            (64, 48)
        );

        let mut wrong_uuid = avif.clone();
        wrong_uuid.extend_from_slice(&35u32.to_be_bytes());
        wrong_uuid.extend_from_slice(b"uuid");
        wrong_uuid.extend_from_slice(b"other-uuid-value");
        wrong_uuid.extend_from_slice(b"lubanpng:v1");
        assert!(!has_marker(&wrong_uuid, ImageFormat::Avif));

        let mut wrong_payload = avif.clone();
        wrong_payload.extend_from_slice(&35u32.to_be_bytes());
        wrong_payload.extend_from_slice(b"uuid");
        wrong_payload.extend_from_slice(AVIF_MARKER_UUID);
        wrong_payload.extend_from_slice(b"notamarker1");
        assert!(!has_marker(&wrong_payload, ImageFormat::Avif));

        let mut box64 = Vec::new();
        box64.extend_from_slice(&16u32.to_be_bytes());
        box64.extend_from_slice(b"ftypavif\0\0\0\0");
        box64.extend_from_slice(&1u32.to_be_bytes());
        box64.extend_from_slice(b"free");
        box64.extend_from_slice(&20u64.to_be_bytes());
        box64.extend_from_slice(&[0u8; 4]);
        box64.extend_from_slice(&35u32.to_be_bytes());
        box64.extend_from_slice(b"uuid");
        box64.extend_from_slice(AVIF_MARKER_UUID);
        box64.extend_from_slice(b"lubanpng:v2");
        assert!(has_marker(&box64, ImageFormat::Avif));

        let mut eof_box = Vec::new();
        eof_box.extend_from_slice(&16u32.to_be_bytes());
        eof_box.extend_from_slice(b"ftypavif\0\0\0\0");
        eof_box.extend_from_slice(&0u32.to_be_bytes());
        eof_box.extend_from_slice(b"mdat");
        eof_box.extend_from_slice(&[1, 2, 3, 4]);
        let marked_eof = embed_marker(&eof_box, ImageFormat::Avif).unwrap();
        assert!(has_marker(&marked_eof, ImageFormat::Avif));
        assert_eq!(
            u32::from_be_bytes(marked_eof[16..20].try_into().unwrap()),
            12
        );
    }

    #[test]
    fn finalize_same_format_keeps_original_when_marker_pushes_over_original_size() {
        let candidate = sample_png(16, 16);
        let mut slightly_larger_original = candidate.clone();
        slightly_larger_original.extend_from_slice(&[0u8; 10]);
        let decided =
            finalize_same_format(&slightly_larger_original, ImageFormat::Png, candidate).unwrap();
        assert_eq!(decided.data, slightly_larger_original);
        assert!(!has_marker(&decided.data, ImageFormat::Png));
    }
}
