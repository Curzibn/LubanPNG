use crate::config::{AppConfig, JpegSmartConfig};
use crate::domain::compression::CompressionResult;
use crate::error::{AppError, AppResult};
use crate::i18n::compression;
use crate::infrastructure::compression::exif;
use crate::infrastructure::compression::jpeg_smart::{
    decide_compression_strategy, estimate_jpeg_quality,
};
use crate::infrastructure::compression::marker;
use crate::infrastructure::compression::quality::meets_floor;
use crate::infrastructure::compression::CompressionStrategy;
use async_trait::async_trait;
use image::{ImageFormat, RgbImage};
use mozjpeg::{ColorSpace, Compress};
use std::panic;

pub struct JpegCompressionStrategy;

#[async_trait]
impl CompressionStrategy for JpegCompressionStrategy {
    async fn compress(&self, input: &[u8], config: &AppConfig) -> AppResult<CompressionResult> {
        if marker::has_marker(input, ImageFormat::Jpeg) {
            return Ok(CompressionResult::new(input.to_vec(), ImageFormat::Jpeg));
        }
        let estimated_quality = estimate_jpeg_quality(input).unwrap_or(None);

        let decision = decide_compression_strategy(
            estimated_quality,
            &config.jpeg_smart,
            config.jpeg_smart.min_quality,
            config.jpeg_smart.max_quality,
        );

        if !decision.should_compress {
            return Ok(CompressionResult::new(input.to_vec(), ImageFormat::Jpeg));
        }

        let orientation = exif::read_jpeg_orientation(input).filter(|&value| (2..=8).contains(&value));
        let rgb = image::load_from_memory(input)?.to_rgb8();
        let encoded = encode_jpeg_smart(
            &rgb,
            decision.target_quality,
            &config.jpeg_smart,
            config.jpeg_smart.max_quality,
        )?;
        let candidate = match orientation {
            Some(value) => exif::inject_jpeg_orientation(&encoded, value)
                .ok_or_else(|| AppError::compression(compression::exif_embed("jpeg")))?,
            None => encoded,
        };
        marker::finalize_same_format(input, ImageFormat::Jpeg, candidate)
    }
}

pub fn encode_jpeg_smart(
    rgb: &RgbImage,
    target_quality: u8,
    config: &JpegSmartConfig,
    max_quality: u8,
) -> AppResult<Vec<u8>> {
    let width = rgb.width() as usize;
    let height = rgb.height() as usize;
    let compressed = compress_jpeg_with_quality(rgb.as_raw(), width, height, target_quality)?;
    let Some(min_ssim) = config.min_ssim_score else {
        return Ok(compressed);
    };
    if meets_floor(rgb, &compressed, min_ssim) {
        return Ok(compressed);
    }
    let higher_quality = (target_quality as f32 * 1.1).min(max_quality as f32) as u8;
    compress_jpeg_with_quality(rgb.as_raw(), width, height, higher_quality)
}

fn compress_jpeg_with_quality(
    rgb_data: &[u8],
    width: usize,
    height: usize,
    quality: u8,
) -> AppResult<Vec<u8>> {
    let result = panic::catch_unwind(|| -> std::io::Result<Vec<u8>> {
        let mut comp = Compress::new(ColorSpace::JCS_RGB);
        comp.set_quality(quality as f32);
        comp.set_size(width, height);

        let mut comp = comp.start_compress(Vec::new())?;
        comp.write_scanlines(rgb_data)?;
        comp.finish()
    });

    match result {
        Ok(Ok(data)) => Ok(data),
        Ok(Err(e)) => Err(crate::error::AppError::compression(
            compression::jpeg_encode(e),
        )),
        Err(_) => Err(crate::error::AppError::compression(
            compression::jpeg_panic(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, GenericImageView, RgbImage};

    fn photo_like_image(w: u32, h: u32) -> DynamicImage {
        let mut img = RgbImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                img.put_pixel(
                    x,
                    y,
                    image::Rgb([
                        ((x * x / 7 + y * 3) % 256) as u8,
                        ((x + y * y / 5) % 256) as u8,
                        ((x * y / 3) % 256) as u8,
                    ]),
                );
            }
        }
        DynamicImage::ImageRgb8(img)
    }

    #[tokio::test]
    async fn jpeg_strategy_compresses_and_keeps_dimensions() {
        let img = photo_like_image(256, 256);
        let mut original = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut original, 90);
        img.write_with_encoder(encoder).unwrap();

        let config = crate::config::AppConfig::default();
        let result = JpegCompressionStrategy
            .compress(&original, &config)
            .await
            .unwrap();

        assert_eq!(result.format, ImageFormat::Jpeg);
        let decoded = image::load_from_memory(&result.data).unwrap();
        assert_eq!(decoded.width(), 256);
        assert_eq!(decoded.height(), 256);
        assert!(
            result.data.len() < original.len(),
            "compressed {} should be smaller than original {}",
            result.data.len(),
            original.len()
        );
    }

    #[test]
    fn smart_encoder_writes_a_decodable_jpeg() {
        let rgb = photo_like_image(64, 64).to_rgb8();
        let config = crate::config::JpegSmartConfig::default();
        let data = encode_jpeg_smart(&rgb, 80, &config, 100).unwrap();
        assert_eq!(&data[..2], &[0xFF, 0xD8]);
        assert_eq!(
            image::load_from_memory(&data).unwrap().dimensions(),
            (64, 64)
        );
    }

    #[tokio::test]
    async fn jpeg_strategy_preserves_orientation_strips_bloat_and_skips_recompression() {
        let img = photo_like_image(160, 120).to_rgb8();
        let config = crate::config::AppConfig::default();

        for orientation in 2..=8u8 {
            let mut raw = Vec::new();
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut raw, 95);
            DynamicImage::ImageRgb8(img.clone())
                .write_with_encoder(encoder)
                .unwrap();

            let mut bloated_payload = Vec::new();
            bloated_payload.extend_from_slice(b"Exif\0\0MM\x00\x2A\x00\x00\x00\x08\x00\x01\x01\x12\x00\x03\x00\x00\x00\x01");
            bloated_payload.extend_from_slice(&[0x00, orientation, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
            bloated_payload.extend(std::iter::repeat_n(0x55u8, 8192));
            let seg_len = (2 + bloated_payload.len()) as u16;
            let mut original = Vec::with_capacity(raw.len() + 2 + seg_len as usize);
            original.extend_from_slice(&raw[..2]);
            original.extend_from_slice(&[0xFF, 0xE1]);
            original.extend_from_slice(&seg_len.to_be_bytes());
            original.extend_from_slice(&bloated_payload);
            original.extend_from_slice(&raw[2..]);

            let first = JpegCompressionStrategy
                .compress(&original, &config)
                .await
                .unwrap();
            assert!(first.data.len() < original.len());
            assert!(marker::has_marker(&first.data, ImageFormat::Jpeg));
            assert_eq!(exif::read_jpeg_orientation(&first.data), Some(orientation));

            let parsed = img_parts::jpeg::Jpeg::from_bytes(first.data.clone().into()).unwrap();
            let app1_segments: Vec<_> = parsed
                .segments()
                .iter()
                .filter(|seg| seg.marker() == 0xE1)
                .collect();
            assert_eq!(app1_segments.len(), 1);
            assert_eq!(app1_segments[0].contents().len(), 32);

            let second = JpegCompressionStrategy
                .compress(&first.data, &config)
                .await
                .unwrap();
            assert_eq!(second.data, first.data);
            assert_eq!(exif::read_jpeg_orientation(&second.data), Some(orientation));
        }

        let mut orient_one_raw = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut orient_one_raw, 95);
        DynamicImage::ImageRgb8(img.clone())
            .write_with_encoder(encoder)
            .unwrap();
        let mut orient_one_exif = Vec::new();
        orient_one_exif.extend_from_slice(&orient_one_raw[..2]);
        orient_one_exif.extend_from_slice(&[
            0xFF, 0xE1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0x00, 0x00, b'M', b'M', 0x00, 0x2A,
            0x00, 0x00, 0x00, 0x08, 0x00, 0x01, 0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01,
            0x00, 1, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ]);
        orient_one_exif.extend_from_slice(&orient_one_raw[2..]);
        let compressed_one = JpegCompressionStrategy
            .compress(&orient_one_exif, &config)
            .await
            .unwrap();
        assert!(marker::has_marker(&compressed_one.data, ImageFormat::Jpeg));
        assert_eq!(exif::read_jpeg_orientation(&compressed_one.data), None);
        let parsed_one = img_parts::jpeg::Jpeg::from_bytes(compressed_one.data.into()).unwrap();
        assert!(!parsed_one
            .segments()
            .iter()
            .any(|seg| seg.marker() == 0xE1));

        let mut normal = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut normal, 95);
        DynamicImage::ImageRgb8(img)
            .write_with_encoder(encoder)
            .unwrap();
        let compressed_normal = JpegCompressionStrategy
            .compress(&normal, &config)
            .await
            .unwrap();
        assert!(marker::has_marker(&compressed_normal.data, ImageFormat::Jpeg));
        assert_eq!(exif::read_jpeg_orientation(&compressed_normal.data), None);
        let parsed_normal =
            img_parts::jpeg::Jpeg::from_bytes(compressed_normal.data.into()).unwrap();
        assert!(!parsed_normal
            .segments()
            .iter()
            .any(|seg| seg.marker() == 0xE1));
    }
}
