use crate::config::AppConfig;
use crate::domain::compression::CompressionResult;
use crate::error::AppResult;
use crate::infrastructure::compression::apng::compress_apng;
use crate::infrastructure::compression::marker;
use crate::infrastructure::compression::png_smart::compress_png_smart;
use crate::infrastructure::compression::probe;
use crate::infrastructure::compression::CompressionStrategy;
use async_trait::async_trait;
use image::ImageFormat;

pub struct PngCompressionStrategy;

#[async_trait]
impl CompressionStrategy for PngCompressionStrategy {
    async fn compress(&self, input: &[u8], config: &AppConfig) -> AppResult<CompressionResult> {
        if marker::has_marker(input, ImageFormat::Png) {
            return Ok(CompressionResult::new(input.to_vec(), ImageFormat::Png));
        }
        let data = if probe::is_animated(input, ImageFormat::Png) {
            compress_apng(input, config)?
        } else {
            let img = image::load_from_memory(input)?;
            compress_png_smart(img, input.to_vec(), &config.png_smart, &config.imagequant)?
        };
        marker::finalize_same_format(input, ImageFormat::Png, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::compression::apng::tests::{decode_frames, sample_apng};
    use image::{DynamicImage, GenericImageView, RgbaImage};
    use std::io::Cursor;

    #[tokio::test]
    async fn png_and_apng_strategies_embed_marker_and_skip_recompression() {
        let mut img = RgbaImage::new(128, 128);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = image::Rgba([(x * 2) as u8, (y * 2) as u8, ((x + y) % 256) as u8, 255]);
        }
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();

        let config = AppConfig::default();
        let first = PngCompressionStrategy.compress(&png, &config).await.unwrap();
        assert!(first.data.len() < png.len());
        assert!(marker::has_marker(&first.data, ImageFormat::Png));
        assert_eq!(
            image::load_from_memory(&first.data).unwrap().dimensions(),
            (128, 128)
        );
        let second = PngCompressionStrategy
            .compress(&first.data, &config)
            .await
            .unwrap();
        assert_eq!(second.data, first.data);

        let apng = sample_apng(4);
        let apng_first = PngCompressionStrategy
            .compress(&apng, &config)
            .await
            .unwrap();
        assert!(apng_first.data.len() < apng.len());
        assert!(marker::has_marker(&apng_first.data, ImageFormat::Png));
        assert_eq!(decode_frames(&apng_first.data).len(), 4);
        let apng_second = PngCompressionStrategy
            .compress(&apng_first.data, &config)
            .await
            .unwrap();
        assert_eq!(apng_second.data, apng_first.data);
    }

    #[tokio::test]
    async fn unshrinkable_png_keeps_original_without_marker() {
        let mut tiny = Vec::new();
        let img = RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255]));
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut tiny), ImageFormat::Png)
            .unwrap();
        let optimized = crate::infrastructure::compression::png_smart::optimize_with_oxipng(&tiny, 6)
            .unwrap();
        let result = PngCompressionStrategy
            .compress(&optimized, &AppConfig::default())
            .await
            .unwrap();
        assert_eq!(result.data, optimized);
        assert!(!marker::has_marker(&result.data, ImageFormat::Png));
    }
}
