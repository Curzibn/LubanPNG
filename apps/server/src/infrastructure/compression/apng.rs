use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::i18n::compression;
use crate::infrastructure::compression::png_smart::{optimize_with_oxipng, palette_chunks};
use crate::infrastructure::compression::probe;
use crate::infrastructure::compression::quantize::{
    extract_lossless_palette, quantize_frames, QuantizeOptions, Quantized,
};
use image::codecs::png::PngDecoder;
use image::{AnimationDecoder, Frame, RgbaImage};
use std::io::Cursor;

pub fn frame_delay_millis(frame: &Frame) -> f64 {
    let (numerator, denominator) = frame.delay().numer_denom_ms();
    numerator as f64 / denominator.max(1) as f64
}

fn png_error(err: ::png::EncodingError) -> AppError {
    AppError::compression(compression::apng_encode(err))
}

fn optimize_apng_candidate(data: Vec<u8>, config: &AppConfig) -> Vec<u8> {
    if !config.png_smart.use_oxipng {
        return data;
    }
    match optimize_with_oxipng(&data, config.png_smart.oxipng_level) {
        Ok(optimized) if optimized.len() < data.len() => optimized,
        _ => data,
    }
}

pub fn compress_apng(input: &[u8], config: &AppConfig) -> AppResult<Vec<u8>> {
    let frames = PngDecoder::new(Cursor::new(input))?
        .apng()?
        .into_frames()
        .collect_frames()?;
    let lossless = optimize_apng_candidate(input.to_vec(), config);
    if !config.png_smart.enabled {
        return Ok(lossless);
    }
    let Some(first) = frames.first() else {
        return Ok(lossless);
    };
    let (width, height) = first.buffer().dimensions();
    let buffers: Vec<RgbaImage> = frames.iter().map(|frame| frame.buffer().clone()).collect();
    let delays: Vec<u16> = frames
        .iter()
        .map(|frame| {
            frame_delay_millis(frame)
                .round()
                .clamp(0.0, f64::from(u16::MAX)) as u16
        })
        .collect();
    let plays = probe::png_animation(input)
        .map(|animation| animation.plays)
        .unwrap_or(0);
    let quantized = match extract_lossless_palette(&buffers, 256) {
        Some(exact) => exact,
        None => match quantize_frames(
            &buffers,
            QuantizeOptions {
                min_quality: config.imagequant.min_quality,
                max_quality: config.imagequant.max_quality,
                speed: config.imagequant.speed,
                dithering: 0.0,
                max_colors: 256,
                last_index_transparent: false,
            },
        ) {
            Ok(quantized) => quantized,
            Err(_) => return Ok(lossless),
        },
    };
    let encoded = encode_apng(&quantized, &delays, width, height, plays)?;
    let optimized = optimize_apng_candidate(encoded, config);
    Ok(if optimized.len() < lossless.len() {
        optimized
    } else {
        lossless
    })
}

pub fn encode_apng(
    quantized: &Quantized,
    delays_ms: &[u16],
    width: u32,
    height: u32,
    plays: u32,
) -> AppResult<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = ::png::Encoder::new(&mut out, width, height);
        encoder.set_color(::png::ColorType::Indexed);
        encoder.set_depth(::png::BitDepth::Eight);
        encoder.set_compression(::png::Compression::High);
        let (palette, trns) = palette_chunks(&quantized.palette);
        encoder.set_palette(palette);
        if let Some(alpha) = trns {
            encoder.set_trns(alpha);
        }
        encoder
            .set_animated(quantized.frames.len() as u32, plays)
            .map_err(png_error)?;
        let mut writer = encoder.write_header().map_err(png_error)?;
        for (indices, delay) in quantized.frames.iter().zip(delays_ms) {
            writer.set_frame_delay(*delay, 1000).map_err(png_error)?;
            writer.write_image_data(indices).map_err(png_error)?;
        }
        writer.finish().map_err(png_error)?;
    }
    Ok(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use image::{Delay, RgbaImage};
    use std::time::Duration;

    fn frame_image(step: u32) -> RgbaImage {
        let mut image = RgbaImage::new(48, 48);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            let on = matches!((x / 8 + y / 8 + step) % 3, 0);
            *pixel = if on {
                image::Rgba([200, 40, 30, 255])
            } else {
                image::Rgba([(x * 5) as u8, (y * 5) as u8, 90, 255])
            };
        }
        image
    }

    fn translucent_frame_image(step: u32) -> RgbaImage {
        let mut image = RgbaImage::new(128, 128);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            let dx = x as f64 - 64.0;
            let dy = y as f64 - 64.0;
            let dist = (dx * dx + dy * dy).sqrt();
            let angle = dy.atan2(dx);
            *pixel = if dist < 34.0 {
                let r = (150.0 + 95.0 * ((x as f64 * 0.23 + step as f64).sin())) as u8;
                let g = (110.0 + 110.0 * ((y as f64 * 0.19 - step as f64 * 0.7).cos())) as u8;
                let b = (120.0 + 105.0 * ((dist * 0.35 + angle * 2.0).sin())) as u8;
                image::Rgba([r, g, b, 255])
            } else if dist < 56.0 {
                let a = ((1.0 - (dist - 34.0) / 22.0) * 220.0).clamp(1.0, 220.0) as u8;
                let r = (128.0 + 115.0 * (angle * 3.0 + step as f64).sin()) as u8;
                let g = (128.0 + 115.0 * (angle * 2.0 - dist * 0.1).cos()) as u8;
                let b = (160.0 + 90.0 * (angle * 4.0).sin()) as u8;
                image::Rgba([r, g, b, a])
            } else {
                image::Rgba([(x * 13) as u8, (y * 17) as u8, 99, 0])
            };
        }
        image
    }

    pub fn sample_apng(frames: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = ::png::Encoder::new(&mut out, 48, 48);
            encoder.set_color(::png::ColorType::Rgba);
            encoder.set_depth(::png::BitDepth::Eight);
            encoder.set_animated(frames, 0).unwrap();
            encoder.set_frame_delay(8, 100).unwrap();
            let mut writer = encoder.write_header().unwrap();
            for step in 0..frames {
                writer.write_image_data(frame_image(step).as_raw()).unwrap();
            }
            writer.finish().unwrap();
        }
        out
    }

    pub fn decode_frames(data: &[u8]) -> Vec<Frame> {
        PngDecoder::new(Cursor::new(data))
            .unwrap()
            .apng()
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap()
    }

    #[test]
    fn animated_png_keeps_every_frame_and_timing() {
        let original = sample_apng(4);
        let config = AppConfig::default();
        let compressed = compress_apng(&original, &config).unwrap();
        let frames = decode_frames(&compressed);
        assert_eq!(frames.len(), 4);
        for frame in &frames {
            assert_eq!(frame.buffer().dimensions(), (48, 48));
            let millis = frame_delay_millis(frame);
            assert!(
                (millis - 80.0).abs() < 1.5,
                "delay {} should stay near 80ms",
                millis
            );
        }
        assert!(
            compressed.len() < original.len(),
            "{} < {}",
            compressed.len(),
            original.len()
        );
        let expected: Duration = Delay::from_numer_denom_ms(80, 1).into();
        assert_eq!(expected, Duration::from_millis(80));
    }

    #[test]
    fn translucent_apng_preserves_frames_alpha_and_trims_trns() {
        let mut original = Vec::new();
        {
            let mut encoder = ::png::Encoder::new(&mut original, 128, 128);
            encoder.set_color(::png::ColorType::Rgba);
            encoder.set_depth(::png::BitDepth::Eight);
            encoder.set_animated(3, 0).unwrap();
            encoder.set_frame_delay(10, 100).unwrap();
            let mut writer = encoder.write_header().unwrap();
            for step in 0..3 {
                writer
                    .write_image_data(translucent_frame_image(step).as_raw())
                    .unwrap();
            }
            writer.finish().unwrap();
        }

        let compressed = compress_apng(&original, &AppConfig::default()).unwrap();
        assert!(compressed.len() < original.len());
        let decoder = ::png::Decoder::new(Cursor::new(&compressed));
        let reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().color_type, ::png::ColorType::Indexed);
        let trns = reader.info().trns.as_ref().unwrap();
        assert_ne!(*trns.last().unwrap(), 255);

        let frames = decode_frames(&compressed);
        assert_eq!(frames.len(), 3);
        for frame in &frames {
            let buf = frame.buffer();
            assert_eq!(buf.get_pixel(0, 0)[3], 0);
            assert!(
                buf.get_pixel(64, 64)[3] >= 220,
                "center alpha={}",
                buf.get_pixel(64, 64)[3]
            );
            let glow_alpha = buf.get_pixel(106, 64)[3];
            assert!(glow_alpha > 0 && glow_alpha < 255, "alpha={glow_alpha}");
        }
    }

    #[test]
    fn low_color_apng_stays_lossless_even_with_capped_quality() {
        let palette = [
            image::Rgba([0, 0, 0, 0]),
            image::Rgba([220, 40, 60, 255]),
            image::Rgba([40, 140, 220, 255]),
            image::Rgba([80, 200, 120, 140]),
        ];
        let mut raw_frames = Vec::new();
        for step in 0..3u32 {
            let mut img = RgbaImage::new(48, 48);
            for (x, y, pixel) in img.enumerate_pixels_mut() {
                let idx = (((x / 8) + (y / 8) + step) % 4) as usize;
                *pixel = if idx == 0 {
                    image::Rgba([(x * 11) as u8, (y * 17) as u8, 200, 0])
                } else {
                    palette[idx]
                };
            }
            raw_frames.push(img);
        }

        let mut original = Vec::new();
        {
            let mut encoder = ::png::Encoder::new(&mut original, 48, 48);
            encoder.set_color(::png::ColorType::Rgba);
            encoder.set_depth(::png::BitDepth::Eight);
            encoder.set_animated(3, 0).unwrap();
            encoder.set_frame_delay(10, 100).unwrap();
            let mut writer = encoder.write_header().unwrap();
            for frame in &raw_frames {
                writer.write_image_data(frame.as_raw()).unwrap();
            }
            writer.finish().unwrap();
        }

        let mut config = AppConfig::default();
        config.imagequant.max_quality = 50;
        let compressed = compress_apng(&original, &config).unwrap();
        assert!(compressed.len() < original.len());

        let decoded = decode_frames(&compressed);
        assert_eq!(decoded.len(), 3);
        for (before, after) in raw_frames.iter().zip(&decoded) {
            for (bp, ap) in before.pixels().zip(after.buffer().pixels()) {
                assert_eq!(bp[3], ap[3]);
                if bp[3] > 0 {
                    assert_eq!(bp, ap);
                }
            }
        }
    }
}
