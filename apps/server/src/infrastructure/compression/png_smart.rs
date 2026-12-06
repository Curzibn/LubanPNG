use crate::config::{ImageQuantConfig, PngSmartConfig};
use crate::i18n::{compression, CompressionDetail};
use crate::infrastructure::compression::quantize::{extract_lossless_palette, quantize_image};
use image::{ColorType, DynamicImage, ImageFormat, RgbaImage};
use imagequant::RGBA;
use std::io::Cursor;

pub fn should_use_imagequant(img: &DynamicImage, config: &PngSmartConfig) -> bool {
    if !config.enabled {
        return false;
    }

    matches!(
        img.color(),
        ColorType::L8
            | ColorType::La8
            | ColorType::Rgb8
            | ColorType::Rgba8
            | ColorType::L16
            | ColorType::La16
            | ColorType::Rgb16
            | ColorType::Rgba16
            | ColorType::Rgb32F
            | ColorType::Rgba32F
    )
}

fn is_eight_bit_color(color: ColorType) -> bool {
    matches!(
        color,
        ColorType::L8 | ColorType::La8 | ColorType::Rgb8 | ColorType::Rgba8
    )
}

pub(crate) fn palette_chunks(palette: &[RGBA]) -> (Vec<u8>, Option<Vec<u8>>) {
    let plte: Vec<u8> = palette
        .iter()
        .flat_map(|color| [color.r, color.g, color.b])
        .collect();
    let trns = palette
        .iter()
        .rposition(|color| color.a < 255)
        .map(|last| palette[..=last].iter().map(|color| color.a).collect());
    (plte, trns)
}

pub(crate) fn encode_indexed_png(
    palette: &[RGBA],
    indices: &[u8],
    width: u32,
    height: u32,
    compression_level: ::png::Compression,
) -> Result<Vec<u8>, CompressionDetail> {
    let expected_len = (width as usize).saturating_mul(height as usize);
    if palette.is_empty() || width == 0 || height == 0 || indices.len() != expected_len {
        return Err(compression::png_smart_encode("invalid indexed image data"));
    }

    let mut out = Vec::new();
    {
        let mut encoder = ::png::Encoder::new(&mut out, width, height);
        encoder.set_color(::png::ColorType::Indexed);
        encoder.set_depth(::png::BitDepth::Eight);
        encoder.set_compression(compression_level);
        let (plte, trns) = palette_chunks(palette);
        encoder.set_palette(plte);
        if let Some(alpha) = trns {
            encoder.set_trns(alpha);
        }
        let mut writer = encoder
            .write_header()
            .map_err(compression::png_smart_encode)?;
        writer
            .write_image_data(indices)
            .map_err(compression::png_smart_encode)?;
        writer.finish().map_err(compression::png_smart_encode)?;
    }
    Ok(out)
}

pub fn optimize_with_oxipng(png_data: &[u8], level: u8) -> Result<Vec<u8>, CompressionDetail> {
    use oxipng::{optimize_from_memory, Options, StripChunks};

    let mut options = Options::from_preset(level.min(6));
    options.strip = StripChunks::Safe;
    options.optimize_alpha = true;

    optimize_from_memory(png_data, &options).map_err(compression::oxipng_optimize)
}

fn optimize_candidate_with_level(png_data: Vec<u8>, level: u8) -> Vec<u8> {
    match optimize_with_oxipng(&png_data, level) {
        Ok(optimized) if optimized.len() < png_data.len() => optimized,
        _ => png_data,
    }
}

fn optimize_candidate(png_data: Vec<u8>, config: &PngSmartConfig) -> Vec<u8> {
    if !config.use_oxipng {
        return png_data;
    }
    optimize_candidate_with_level(png_data, config.oxipng_level)
}

fn lossless_is_competitive(probed_len: usize, quantized_len: usize) -> bool {
    probed_len.saturating_mul(100) <= quantized_len.saturating_mul(135)
}

fn pick_best_against_lossless(
    original_data: Vec<u8>,
    quantized_best: Vec<u8>,
    config: &PngSmartConfig,
) -> Vec<u8> {
    if !config.use_oxipng {
        return pick_smaller(original_data, quantized_best);
    }
    if original_data.len() <= quantized_best.len() {
        let lossless = optimize_candidate(original_data, config);
        return pick_smaller(lossless, quantized_best);
    }
    let probe_level = 0;
    let probed = match optimize_with_oxipng(&original_data, probe_level) {
        Ok(optimized) if optimized.len() < original_data.len() => optimized,
        _ => original_data.clone(),
    };
    if config.oxipng_level <= probe_level {
        return pick_smaller(probed, quantized_best);
    }
    if !lossless_is_competitive(probed.len(), quantized_best.len()) {
        return quantized_best;
    }
    let full = optimize_candidate_with_level(original_data, config.oxipng_level);
    let lossless_best = pick_smaller(probed, full);
    pick_smaller(lossless_best, quantized_best)
}

fn pick_smaller(preferred: Vec<u8>, challenger: Vec<u8>) -> Vec<u8> {
    if challenger.len() < preferred.len() {
        challenger
    } else {
        preferred
    }
}

fn indexed_encode_compression(config: &PngSmartConfig) -> ::png::Compression {
    if config.use_oxipng {
        ::png::Compression::Fast
    } else {
        ::png::Compression::High
    }
}

pub fn compress_png_smart(
    img: DynamicImage,
    original_data: Vec<u8>,
    config: &PngSmartConfig,
    quant: &ImageQuantConfig,
) -> Result<Vec<u8>, CompressionDetail> {
    if !should_use_imagequant(&img, config) {
        return Ok(optimize_candidate(original_data, config));
    }

    if img.color() == ColorType::L8 {
        return Ok(optimize_candidate(original_data, config));
    }

    let eight_bit = is_eight_bit_color(img.color());
    let rgba = img.to_rgba8();

    if eight_bit {
        if let Some(exact) = extract_lossless_palette(std::slice::from_ref(&rgba), 256) {
            if let Ok(indexed) = encode_indexed_png(
                &exact.palette,
                &exact.frames[0],
                rgba.width(),
                rgba.height(),
                indexed_encode_compression(config),
            ) {
                let indexed_best = optimize_candidate(indexed, config);
                return Ok(pick_smaller(original_data, indexed_best));
            }
            return Ok(optimize_candidate(original_data, config));
        }
    }

    let Ok(quantized_raw) = try_imagequant(&rgba, config, quant) else {
        return Ok(optimize_candidate(original_data, config));
    };
    let quantized_best = optimize_candidate(quantized_raw, config);
    Ok(pick_best_against_lossless(
        original_data,
        quantized_best,
        config,
    ))
}

pub fn encode_png_smart(
    img: DynamicImage,
    config: &PngSmartConfig,
    quant: &ImageQuantConfig,
) -> Result<Vec<u8>, CompressionDetail> {
    let mut baseline = Vec::new();
    img.write_to(&mut Cursor::new(&mut baseline), ImageFormat::Png)
        .map_err(compression::text)?;
    compress_png_smart(img, baseline, config, quant)
}

fn try_imagequant(
    rgba: &RgbaImage,
    config: &PngSmartConfig,
    quant: &ImageQuantConfig,
) -> Result<Vec<u8>, CompressionDetail> {
    let (palette, indices) =
        quantize_image(rgba, quant.min_quality, quant.max_quality, quant.speed, 1.0)?;
    encode_indexed_png(
        &palette,
        &indices,
        rgba.width(),
        rgba.height(),
        indexed_encode_compression(config),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, GenericImageView, RgbaImage};

    fn gradient_image(w: u32, h: u32) -> DynamicImage {
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                img.put_pixel(
                    x,
                    y,
                    image::Rgba([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8, 255]),
                );
            }
        }
        DynamicImage::ImageRgba8(img)
    }

    fn complex_transparent_gradient(w: u32, h: u32) -> DynamicImage {
        let mut img = RgbaImage::new(w, h);
        let wf = w as f64;
        let hf = h as f64;
        for y in 0..h {
            for x in 0..w {
                let u = x as f64 / wf;
                let v = y as f64 / hf;
                let dx = u - 0.5;
                let dy = v - 0.5;
                let dist = (dx * dx + dy * dy).sqrt();
                let angle = dy.atan2(dx);
                let pixel = if dist < 0.25 {
                    let weave = ((u * 80.0).sin() * (v * 80.0).cos() * 40.0) as i32;
                    let r =
                        (180.0 + 70.0 * (angle * 3.0).sin() + weave as f64).clamp(0.0, 255.0) as u8;
                    let g = (110.0 + 90.0 * (u * 5.0 + v * 3.0).cos() + weave as f64)
                        .clamp(0.0, 255.0) as u8;
                    let b = (90.0 + 120.0 * (v * 6.0).sin() - weave as f64).clamp(0.0, 255.0) as u8;
                    image::Rgba([r, g, b, 255])
                } else if dist < 0.48 {
                    let a = ((1.0 - (dist - 0.25) / 0.23) * 230.0).clamp(1.0, 230.0) as u8;
                    let r = (128.0 + 127.0 * (angle * 2.0 + dist * 12.0).sin()) as u8;
                    let g = (128.0 + 127.0 * (angle * 3.0 - dist * 9.0).cos()) as u8;
                    let b = (128.0 + 127.0 * (angle * 5.0 + dist * 7.0).sin()) as u8;
                    image::Rgba([r, g, b, a])
                } else {
                    image::Rgba([((x * 37) % 251) as u8, ((y * 59) % 241) as u8, 173, 0])
                };
                img.put_pixel(x, y, pixel);
            }
        }
        DynamicImage::ImageRgba8(img)
    }

    fn low_color_transparent_image(w: u32, h: u32) -> DynamicImage {
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let block = ((x / 16) * 7 + (y / 16) * 11) % 64;
                let pixel = if x < w / 5 {
                    image::Rgba([
                        ((x * 19 + y * 31) % 255) as u8,
                        ((x * 43) % 255) as u8,
                        200,
                        0,
                    ])
                } else if x < w / 2 {
                    let a = (32 + (block % 16) * 12) as u8;
                    image::Rgba([(80 + block * 2) as u8, (120 + block) as u8, 210, a])
                } else {
                    image::Rgba([
                        ((block * 13) % 250) as u8,
                        ((block * 29 + 40) % 250) as u8,
                        ((block * 53 + 20) % 250) as u8,
                        255,
                    ])
                };
                img.put_pixel(x, y, pixel);
            }
        }
        DynamicImage::ImageRgba8(img)
    }

    fn encode_png(img: &DynamicImage) -> Vec<u8> {
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn smart_png_compresses_and_keeps_dimensions() {
        let img = gradient_image(512, 512);
        let original = encode_png(&img);

        let config = PngSmartConfig::default();
        let quant = ImageQuantConfig::default();
        let compressed = compress_png_smart(img, original.clone(), &config, &quant).unwrap();

        let decoded = image::load_from_memory(&compressed).unwrap();
        assert_eq!(decoded.width(), 512);
        assert_eq!(decoded.height(), 512);
        assert!(
            compressed.len() < original.len(),
            "compressed {} should be smaller than original {}",
            compressed.len(),
            original.len()
        );
    }

    #[test]
    fn oxipng_alone_shrinks_losslessly() {
        let img = gradient_image(256, 256);
        let original = encode_png(&img);

        let optimized = optimize_with_oxipng(&original, 4).unwrap();
        assert!(optimized.len() < original.len());

        let a = image::load_from_memory(&original).unwrap().to_rgba8();
        let b = image::load_from_memory(&optimized).unwrap().to_rgba8();
        assert_eq!(a, b, "oxipng must be lossless");
    }

    #[test]
    fn oxipng_cleans_hidden_transparent_rgb() {
        let mut img = RgbaImage::new(128, 128);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = if x < 96 {
                image::Rgba([
                    ((x * 37 + y * 13) % 251) as u8,
                    ((x * 17 + y * 59) % 241) as u8,
                    ((x * 71 + y * 29) % 233) as u8,
                    0,
                ])
            } else {
                image::Rgba([220, 40, 80, 255])
            };
        }
        let original = encode_png(&DynamicImage::ImageRgba8(img.clone()));
        let optimized = optimize_with_oxipng(&original, 4).unwrap();
        assert!(optimized.len() * 2 < original.len());

        let decoded = image::load_from_memory(&optimized).unwrap().to_rgba8();
        for (before, after) in img.pixels().zip(decoded.pixels()) {
            assert_eq!(before[3], after[3]);
            if before[3] > 0 {
                assert_eq!(before, after);
            }
        }
    }

    #[test]
    fn imagequant_disabled_falls_back_to_oxipng() {
        let img = gradient_image(128, 128);
        let original = encode_png(&img);

        let config = PngSmartConfig {
            enabled: false,
            ..Default::default()
        };
        let compressed =
            compress_png_smart(img, original.clone(), &config, &ImageQuantConfig::default())
                .unwrap();
        assert!(compressed.len() < original.len());
    }

    #[test]
    fn encode_from_decoded_image_produces_png() {
        let img = gradient_image(64, 64);
        let config = PngSmartConfig::default();
        let encoded = encode_png_smart(img, &config, &ImageQuantConfig::default()).unwrap();
        assert_eq!(&encoded[1..4], b"PNG");
        let decoded = image::load_from_memory(&encoded).unwrap();
        assert_eq!(decoded.dimensions(), (64, 64));
    }

    #[test]
    fn complex_transparent_gradient_quantizes_to_indexed_with_trimmed_trns() {
        let img = complex_transparent_gradient(256, 256);
        let original = encode_png(&img);
        let config = PngSmartConfig {
            enabled: true,
            use_oxipng: false,
            oxipng_level: 4,
        };
        let quant = ImageQuantConfig::default();

        let compressed = compress_png_smart(img, original.clone(), &config, &quant).unwrap();
        assert!(compressed.len() < original.len());

        let decoder = ::png::Decoder::new(Cursor::new(&compressed));
        let reader = decoder.read_info().unwrap();
        let info = reader.info();
        assert_eq!(info.color_type, ::png::ColorType::Indexed);
        assert!(info.palette.is_some());
        let trns = info
            .trns
            .as_ref()
            .expect("transparent image should carry tRNS");
        assert_ne!(
            *trns.last().unwrap(),
            255,
            "trailing opaque tRNS entries must be trimmed"
        );
    }

    #[test]
    fn low_color_image_stays_lossless_even_with_capped_quality_and_no_oxipng() {
        let img = low_color_transparent_image(128, 128);
        let orig_rgba = img.to_rgba8();
        let original = encode_png(&img);
        let config = PngSmartConfig {
            enabled: true,
            use_oxipng: false,
            oxipng_level: 4,
        };
        let quant = ImageQuantConfig {
            min_quality: 0,
            max_quality: 60,
            speed: 1,
        };

        let compressed = compress_png_smart(img, original.clone(), &config, &quant).unwrap();
        assert!(compressed.len() < original.len());

        let decoder = ::png::Decoder::new(Cursor::new(&compressed));
        let reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().color_type, ::png::ColorType::Indexed);

        let decoded = image::load_from_memory(&compressed).unwrap().to_rgba8();
        for (before, after) in orig_rgba.pixels().zip(decoded.pixels()) {
            assert_eq!(before[3], after[3]);
            if before[3] > 0 {
                assert_eq!(before, after, "low-color visible pixels must stay lossless");
            }
        }
    }

    #[test]
    fn high_complexity_transparent_image_quantizes_with_default_config() {
        let mut img = RgbaImage::new(192, 192);
        for y in 0..192u32 {
            for x in 0..192u32 {
                let u = x as f64 / 192.0;
                let v = y as f64 / 192.0;
                let dx = u - 0.5;
                let dy = v - 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                let ang = dy.atan2(dx);
                let hash = ((x.wrapping_mul(2654435761) ^ y.wrapping_mul(2246822519)) >> 16) as u8;
                let pixel = if r < 0.28 {
                    let red =
                        ((128.0 + 110.0 * (u * 13.0 + v * 7.0).sin()) as u8).wrapping_add(hash / 6);
                    let green =
                        ((128.0 + 110.0 * (u * 9.0 - v * 17.0).cos()) as u8).wrapping_add(hash / 5);
                    let blue = ((128.0 + 110.0 * (ang * 4.0 + r * 20.0).sin()) as u8)
                        .wrapping_add(hash / 7);
                    image::Rgba([red, green, blue, 255])
                } else if r < 0.48 {
                    let alpha = ((1.0 - (r - 0.28) / 0.20) * 230.0).clamp(1.0, 230.0) as u8;
                    let red = (128.0 + 125.0 * (ang * 3.0 + r * 18.0).sin()) as u8;
                    let green = (128.0 + 125.0 * (ang * 5.0 - r * 14.0).cos()) as u8;
                    let blue = (128.0 + 125.0 * (ang * 7.0 + r * 11.0).sin()) as u8;
                    image::Rgba([red, green, blue, alpha])
                } else {
                    image::Rgba([hash, hash.wrapping_mul(3), hash.wrapping_mul(7), 0])
                };
                img.put_pixel(x, y, pixel);
            }
        }
        let dyn_img = DynamicImage::ImageRgba8(img.clone());
        let original = encode_png(&dyn_img);
        let config = PngSmartConfig::default();

        let strict_quant = ImageQuantConfig {
            min_quality: 70,
            max_quality: 100,
            speed: 4,
        };
        assert!(
            try_imagequant(&img, &config, &strict_quant).is_err(),
            "test fixture must fail under legacy min_quality=70"
        );

        let lossless = optimize_with_oxipng(&original, config.oxipng_level).unwrap();
        let compressed =
            compress_png_smart(dyn_img, original, &config, &ImageQuantConfig::default()).unwrap();
        assert!(
            compressed.len() * 2 < lossless.len(),
            "quantized {} should be much smaller than lossless {}",
            compressed.len(),
            lossless.len()
        );
        let decoder = ::png::Decoder::new(Cursor::new(&compressed));
        let reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().color_type, ::png::ColorType::Indexed);
    }

    #[test]
    fn low_color_image_with_oxipng_stays_lossless() {
        let img = low_color_transparent_image(128, 128);
        let orig_rgba = img.to_rgba8();
        let original = encode_png(&img);
        let config = PngSmartConfig::default();
        let quant = ImageQuantConfig {
            min_quality: 0,
            max_quality: 60,
            speed: 1,
        };

        let compressed = compress_png_smart(img, original.clone(), &config, &quant).unwrap();
        assert!(compressed.len() < original.len());

        let decoded = image::load_from_memory(&compressed).unwrap().to_rgba8();
        for (before, after) in orig_rgba.pixels().zip(decoded.pixels()) {
            assert_eq!(before[3], after[3]);
            if before[3] > 0 {
                assert_eq!(before, after);
            }
        }
    }

    #[test]
    fn prefers_lossless_when_smaller_than_quantized() {
        let img = gradient_image(256, 256);
        let orig_rgba = img.to_rgba8();
        let original = encode_png(&img);
        let config = PngSmartConfig::default();
        let quant = ImageQuantConfig::default();

        let lossless = optimize_with_oxipng(&original, config.oxipng_level).unwrap();
        let quantized_only = optimize_with_oxipng(
            &try_imagequant(&orig_rgba, &config, &quant).unwrap(),
            config.oxipng_level,
        )
        .unwrap();
        assert!(
            lossless.len() < quantized_only.len(),
            "test fixture requires lossless {} < quantized {}",
            lossless.len(),
            quantized_only.len()
        );

        let result = compress_png_smart(img, original, &config, &quant).unwrap();
        assert_eq!(result.len(), lossless.len());
        let decoded = image::load_from_memory(&result).unwrap().to_rgba8();
        assert_eq!(decoded, orig_rgba);
    }

    #[test]
    fn palette_chunks_omits_trns_for_opaque_and_trims_trailing_opaque() {
        let opaque = vec![
            RGBA {
                r: 10,
                g: 20,
                b: 30,
                a: 255,
            },
            RGBA {
                r: 40,
                g: 50,
                b: 60,
                a: 255,
            },
        ];
        let (plte, trns) = palette_chunks(&opaque);
        assert_eq!(plte, vec![10, 20, 30, 40, 50, 60]);
        assert!(trns.is_none());

        let mixed = vec![
            RGBA {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
            RGBA {
                r: 10,
                g: 20,
                b: 30,
                a: 128,
            },
            RGBA {
                r: 40,
                g: 50,
                b: 60,
                a: 255,
            },
            RGBA {
                r: 70,
                g: 80,
                b: 90,
                a: 255,
            },
        ];
        let (_, trns) = palette_chunks(&mixed);
        assert_eq!(trns, Some(vec![0, 128]));
    }
}
