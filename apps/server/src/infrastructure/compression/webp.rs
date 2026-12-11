use crate::config::{AppConfig, WebpSmartConfig};
use crate::domain::compression::CompressionResult;
use crate::error::{AppError, AppResult};
use crate::i18n::compression;
use crate::infrastructure::compression::marker;
use crate::infrastructure::compression::probe;
use crate::infrastructure::compression::quality::{calculate_ssim, meets_floor};
use crate::infrastructure::compression::CompressionStrategy;
use async_trait::async_trait;
use image::{DynamicImage, ImageFormat, RgbImage, RgbaImage};

const MAX_ANIMATED_SSIM_SAMPLES: usize = 8;

pub struct WebpCompressionStrategy;

#[async_trait]
impl CompressionStrategy for WebpCompressionStrategy {
    async fn compress(&self, input: &[u8], config: &AppConfig) -> AppResult<CompressionResult> {
        if marker::has_marker(input, ImageFormat::WebP) {
            return Ok(CompressionResult::new(input.to_vec(), ImageFormat::WebP));
        }
        let data = if probe::webp_is_animated(input) {
            compress_animated_webp(input, &config.webp_smart)?
        } else {
            compress_static_webp(input, &config.webp_smart)?
        };
        marker::finalize_same_format(input, ImageFormat::WebP, data)
    }
}

fn next_higher_quality(quality: u8) -> u8 {
    (f32::from(quality) * 1.1).floor().min(100.0) as u8
}

fn sample_frame_indices(frame_count: usize, max_samples: usize) -> Vec<usize> {
    if frame_count == 0 || max_samples == 0 {
        return Vec::new();
    }
    if frame_count <= max_samples {
        return (0..frame_count).collect();
    }
    if max_samples == 1 {
        return vec![0];
    }
    let last_frame = frame_count - 1;
    let last_slot = max_samples - 1;
    (0..max_samples)
        .map(|slot| (slot * last_frame + last_slot / 2) / last_slot)
        .collect()
}

fn rgba_bytes_to_rgb(pixels: &[u8], width: u32, height: u32) -> Option<RgbImage> {
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if pixels.len() != expected {
        return None;
    }
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for chunk in pixels.chunks_exact(4) {
        rgb.extend_from_slice(&chunk[..3]);
    }
    RgbImage::from_raw(width, height, rgb)
}

fn anim_frame_to_rgb(frame: &::webp::AnimFrame<'_>) -> Option<RgbImage> {
    let (width, height) = (frame.width(), frame.height());
    match frame.get_layout() {
        ::webp::PixelLayout::Rgba => rgba_bytes_to_rgb(frame.get_image(), width, height),
        ::webp::PixelLayout::Rgb => RgbImage::from_raw(width, height, frame.get_image().to_vec()),
    }
}

fn animated_webp_meets_floor(
    frames: &[(Vec<u8>, i32)],
    width: u32,
    height: u32,
    candidate: &[u8],
    floor: f64,
) -> bool {
    let Ok(decoded) = ::webp::AnimDecoder::new(candidate).decode() else {
        return true;
    };
    if decoded.len() == 0 {
        return true;
    }
    let indices = sample_frame_indices(frames.len(), MAX_ANIMATED_SSIM_SAMPLES);
    for idx in indices {
        let Some(reference) = rgba_bytes_to_rgb(&frames[idx].0, width, height) else {
            continue;
        };
        let matched_frame = if decoded.len() == frames.len() {
            decoded.get_frame(idx)
        } else {
            let start_ms = if idx == 0 { 0 } else { frames[idx - 1].1 };
            (0..decoded.len())
                .filter_map(|i| decoded.get_frame(i))
                .find(|frame| frame.get_time_ms() > start_ms)
                .or_else(|| decoded.get_frame(decoded.len() - 1))
        };
        let Some(cand_frame) = matched_frame else {
            continue;
        };
        let Some(cand_rgb) = anim_frame_to_rgb(&cand_frame) else {
            continue;
        };
        if cand_rgb.dimensions() != reference.dimensions() {
            continue;
        }
        if let Ok(score) = calculate_ssim(&reference, &cand_rgb) {
            if score < floor {
                return false;
            }
        }
    }
    true
}

fn encode_animated_webp_frames(
    frames: &[(Vec<u8>, i32)],
    width: u32,
    height: u32,
    loop_count: i32,
    quality: u8,
    method: u8,
) -> AppResult<Vec<u8>> {
    let encoder_config = lossy_config(quality, method)?;
    let mut encoder = ::webp::AnimEncoder::new(width, height, &encoder_config);
    let mut start = 0;
    for (pixels, end) in frames {
        encoder.add_frame(::webp::AnimFrame::from_rgba(pixels, width, height, start));
        start = *end;
    }
    encoder.set_loop_count(loop_count);
    let encoded = encoder.try_encode().map_err(|e| {
        AppError::compression(compression::webp_animated_encode(format!("{:?}", e)))
    })?;
    Ok(encoded.to_vec())
}

fn lossy_config(quality: u8, method: u8) -> AppResult<::webp::WebPConfig> {
    let mut config = ::webp::WebPConfig::new()
        .map_err(|_| AppError::compression(compression::webp_config_init()))?;
    config.lossless = 0;
    config.quality = f32::from(quality.min(100));
    config.method = i32::from(method.min(6));
    config.alpha_compression = 1;
    config.alpha_quality = 100;
    Ok(config)
}

pub fn encode_webp_lossy(image: &RgbaImage, quality: u8, method: u8) -> AppResult<Vec<u8>> {
    let config = lossy_config(quality, method)?;
    let encoded = ::webp::Encoder::from_rgba(image.as_raw(), image.width(), image.height())
        .encode_advanced(&config)
        .map_err(|e| AppError::compression(compression::webp_encode(format!("{:?}", e))))?;
    Ok(encoded.to_vec())
}

pub fn encode_webp_lossless(image: &RgbaImage) -> AppResult<Vec<u8>> {
    let encoded = ::webp::Encoder::from_rgba(image.as_raw(), image.width(), image.height())
        .encode_simple(true, 100.0)
        .map_err(|e| {
            AppError::compression(compression::webp_lossless_encode(format!("{:?}", e)))
        })?;
    Ok(encoded.to_vec())
}

pub fn encode_webp_smart(image: &RgbaImage, config: &WebpSmartConfig) -> AppResult<Vec<u8>> {
    let candidate = encode_webp_lossy(image, config.quality, config.method)?;
    let Some(floor) = config.min_ssim_score else {
        return Ok(candidate);
    };
    let reference = DynamicImage::ImageRgba8(image.clone()).to_rgb8();
    if meets_floor(&reference, &candidate, floor) {
        return Ok(candidate);
    }
    let higher = next_higher_quality(config.quality);
    if higher <= config.quality {
        return Ok(candidate);
    }
    encode_webp_lossy(image, higher, config.method)
}

fn compress_static_webp(input: &[u8], config: &WebpSmartConfig) -> AppResult<Vec<u8>> {
    let image = image::load_from_memory(input)?.to_rgba8();
    let lossy = encode_webp_smart(&image, config)?;
    if !probe::webp_is_lossless(input) {
        return Ok(lossy);
    }
    let lossless = encode_webp_lossless(&image)?;
    Ok(if lossless.len() <= lossy.len() {
        lossless
    } else {
        lossy
    })
}

fn compress_animated_webp(input: &[u8], config: &WebpSmartConfig) -> AppResult<Vec<u8>> {
    let decoded = ::webp::AnimDecoder::new(input)
        .decode()
        .map_err(|e| AppError::compression(compression::webp_animated_decode(e)))?;
    let mut frames: Vec<(Vec<u8>, i32)> = Vec::with_capacity(decoded.len());
    let (mut width, mut height) = (0u32, 0u32);
    for index in 0..decoded.len() {
        let frame = decoded
            .get_frame(index)
            .ok_or_else(|| AppError::compression(compression::webp_frame_read()))?;
        width = frame.width();
        height = frame.height();
        let pixels = match frame.get_layout() {
            ::webp::PixelLayout::Rgba => frame.get_image().to_vec(),
            ::webp::PixelLayout::Rgb => frame
                .get_image()
                .chunks_exact(3)
                .flat_map(|chunk| [chunk[0], chunk[1], chunk[2], 255])
                .collect(),
        };
        frames.push((pixels, frame.get_time_ms()));
    }
    if frames.is_empty() {
        return Err(AppError::compression(compression::webp_no_frames()));
    }
    let loop_count = decoded.loop_count as i32;
    let candidate = encode_animated_webp_frames(
        &frames,
        width,
        height,
        loop_count,
        config.quality,
        config.method,
    )?;
    let Some(floor) = config.min_ssim_score else {
        return Ok(candidate);
    };
    if animated_webp_meets_floor(&frames, width, height, &candidate, floor) {
        return Ok(candidate);
    }
    let higher = next_higher_quality(config.quality);
    if higher <= config.quality {
        return Ok(candidate);
    }
    encode_animated_webp_frames(&frames, width, height, loop_count, higher, config.method)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use image::{GenericImageView, ImageEncoder, RgbImage};

    fn photo_like(w: u32, h: u32, shift: u32) -> RgbaImage {
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                img.put_pixel(
                    x,
                    y,
                    image::Rgba([
                        (((x + shift) * (x + shift) / 7 + y * 3) % 256) as u8,
                        ((x + y * y / 5) % 256) as u8,
                        ((x * y / 3) % 256) as u8,
                        255,
                    ]),
                );
            }
        }
        img
    }

    pub fn sample_lossless_webp(w: u32, h: u32) -> Vec<u8> {
        let image = DynamicImage::ImageRgba8(photo_like(w, h, 0)).to_rgb8();
        let mut out = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut out)
            .write_image(image.as_raw(), w, h, image::ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    pub fn sample_animated_webp(frames: usize) -> Vec<u8> {
        let config = lossy_config(90, 4).unwrap();
        let buffers: Vec<RgbaImage> = (0..frames)
            .map(|i| photo_like(64, 64, i as u32 * 9))
            .collect();
        let mut encoder = ::webp::AnimEncoder::new(64, 64, &config);
        for (index, buffer) in buffers.iter().enumerate() {
            encoder.add_frame(::webp::AnimFrame::from_rgba(
                buffer.as_raw(),
                64,
                64,
                index as i32 * 100,
            ));
        }
        encoder.set_loop_count(0);
        encoder.try_encode().unwrap().to_vec()
    }

    #[test]
    fn lossless_source_is_recompressed_much_smaller() {
        let original = sample_lossless_webp(128, 128);
        let compressed = compress_static_webp(&original, &WebpSmartConfig::default()).unwrap();
        assert_eq!(&compressed[8..12], b"WEBP");
        let decoded = image::load_from_memory(&compressed).unwrap();
        assert_eq!(decoded.dimensions(), (128, 128));
        assert!(
            compressed.len() < original.len(),
            "{} < {}",
            compressed.len(),
            original.len()
        );
    }

    #[test]
    fn animated_source_keeps_frame_count_and_loop() {
        let original = sample_animated_webp(3);
        assert!(probe::webp_is_animated(&original));
        let compressed = compress_animated_webp(&original, &WebpSmartConfig::default()).unwrap();
        let decoded = ::webp::AnimDecoder::new(&compressed).decode().unwrap();
        assert_eq!(decoded.len(), 3);
        assert_eq!(decoded.loop_count, 0);
        let first = decoded.get_frame(0).unwrap();
        assert_eq!((first.width(), first.height()), (64, 64));
        let last = decoded.get_frame(2).unwrap();
        assert!(
            last.get_time_ms() >= 200,
            "last frame ends at {}ms",
            last.get_time_ms()
        );
    }

    #[test]
    fn smart_encoder_output_decodes_with_same_size() {
        let image = photo_like(96, 64, 3);
        let data = encode_webp_smart(&image, &WebpSmartConfig::default()).unwrap();
        let decoded = image::load_from_memory(&data).unwrap();
        assert_eq!(decoded.dimensions(), (96, 64));
        let rgb: RgbImage = decoded.to_rgb8();
        assert_eq!(rgb.dimensions(), (96, 64));
    }

    #[test]
    fn animated_sampling_covers_all_frames_up_to_eight_and_samples_eight_above() {
        assert_eq!(sample_frame_indices(0, 8), Vec::<usize>::new());
        assert_eq!(sample_frame_indices(1, 8), vec![0]);
        assert_eq!(sample_frame_indices(5, 8), vec![0, 1, 2, 3, 4]);
        assert_eq!(sample_frame_indices(8, 8), vec![0, 1, 2, 3, 4, 5, 6, 7]);
        for total in [9usize, 10, 12, 15, 24, 60] {
            let sampled = sample_frame_indices(total, 8);
            assert_eq!(sampled.len(), 8, "total={total}");
            assert_eq!(sampled[0], 0, "total={total}");
            assert_eq!(*sampled.last().unwrap(), total - 1, "total={total}");
            assert!(
                sampled.windows(2).all(|pair| pair[0] < pair[1]),
                "strictly increasing for total={total}: {:?}",
                sampled
            );
        }
    }

    #[test]
    fn animated_webp_ssim_floor_triggers_quality_retry() {
        for frame_count in [4usize, 12usize] {
            let source = sample_animated_webp(frame_count);
            let no_floor = WebpSmartConfig {
                quality: 20,
                method: 2,
                min_ssim_score: None,
            };
            let with_floor = WebpSmartConfig {
                quality: 20,
                method: 2,
                min_ssim_score: Some(0.999),
            };
            let boosted_only = WebpSmartConfig {
                quality: next_higher_quality(20),
                method: 2,
                min_ssim_score: None,
            };

            let base = compress_animated_webp(&source, &no_floor).unwrap();
            let guarded = compress_animated_webp(&source, &with_floor).unwrap();
            let expected_boosted = compress_animated_webp(&source, &boosted_only).unwrap();

            assert_ne!(guarded, base, "frames={frame_count} should retry at higher quality");
            assert_eq!(
                guarded, expected_boosted,
                "frames={frame_count} should match 1.1x boosted quality"
            );
            let decoded = ::webp::AnimDecoder::new(&guarded).decode().unwrap();
            assert_eq!(decoded.len(), frame_count);
        }
    }

    #[tokio::test]
    async fn webp_strategy_embeds_xmp_marker_and_skips_recompression() {
        let config = AppConfig::default();

        let static_orig = sample_lossless_webp(128, 128);
        let static_first = WebpCompressionStrategy
            .compress(&static_orig, &config)
            .await
            .unwrap();
        assert!(static_first.data.len() < static_orig.len());
        assert!(marker::has_marker(&static_first.data, ImageFormat::WebP));
        assert_eq!(
            image::load_from_memory(&static_first.data)
                .unwrap()
                .dimensions(),
            (128, 128)
        );
        let static_second = WebpCompressionStrategy
            .compress(&static_first.data, &config)
            .await
            .unwrap();
        assert_eq!(static_second.data, static_first.data);

        let anim_orig = sample_animated_webp(4);
        let anim_first = WebpCompressionStrategy
            .compress(&anim_orig, &config)
            .await
            .unwrap();
        assert!(anim_first.data.len() < anim_orig.len());
        assert!(marker::has_marker(&anim_first.data, ImageFormat::WebP));
        let decoded = ::webp::AnimDecoder::new(&anim_first.data).decode().unwrap();
        assert_eq!(decoded.len(), 4);
        let anim_second = WebpCompressionStrategy
            .compress(&anim_first.data, &config)
            .await
            .unwrap();
        assert_eq!(anim_second.data, anim_first.data);
    }
}
