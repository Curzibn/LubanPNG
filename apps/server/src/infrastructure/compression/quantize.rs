use crate::i18n::{compression, CompressionDetail};
use image::RgbaImage;
use imagequant::{Attributes, Histogram, RGBA};
use std::cmp::Reverse;
use std::collections::HashMap;

pub struct Quantized {
    pub palette: Vec<RGBA>,
    pub frames: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, Copy)]
pub struct QuantizeOptions {
    pub min_quality: u8,
    pub max_quality: u8,
    pub speed: u8,
    pub dithering: f32,
    pub max_colors: u32,
    pub last_index_transparent: bool,
}

fn liq_pixels(image: &RgbaImage) -> Vec<RGBA> {
    image
        .pixels()
        .map(|pixel| RGBA {
            r: pixel.0[0],
            g: pixel.0[1],
            b: pixel.0[2],
            a: pixel.0[3],
        })
        .collect()
}

fn normalized_rgba(rgba: [u8; 4]) -> [u8; 4] {
    if rgba[3] == 0 {
        [0, 0, 0, 0]
    } else {
        rgba
    }
}

pub fn extract_lossless_palette(frames: &[RgbaImage], max_colors: usize) -> Option<Quantized> {
    let first = frames.first()?;
    let (width, height) = first.dimensions();
    if width == 0 || height == 0 || max_colors == 0 || max_colors > 256 {
        return None;
    }
    if frames
        .iter()
        .any(|frame| frame.width() != width || frame.height() != height)
    {
        return None;
    }

    let mut counts: HashMap<[u8; 4], usize> = HashMap::with_capacity(max_colors + 1);
    for frame in frames {
        for pixel in frame.pixels() {
            let color = normalized_rgba(pixel.0);
            if let Some(count) = counts.get_mut(&color) {
                *count += 1;
            } else {
                if counts.len() >= max_colors {
                    return None;
                }
                counts.insert(color, 1);
            }
        }
    }
    if counts.is_empty() {
        return None;
    }

    let mut entries: Vec<([u8; 4], usize)> = counts.into_iter().collect();
    entries.sort_unstable_by_key(|&(color, count)| (color[3] == 255, Reverse(count), color));

    let mut color_to_index: HashMap<[u8; 4], u8> = HashMap::with_capacity(entries.len());
    let mut palette = Vec::with_capacity(entries.len());
    for (idx, (color, _)) in entries.into_iter().enumerate() {
        color_to_index.insert(color, idx as u8);
        palette.push(RGBA {
            r: color[0],
            g: color[1],
            b: color[2],
            a: color[3],
        });
    }

    let pixel_count = (width as usize) * (height as usize);
    let mut indexed_frames = Vec::with_capacity(frames.len());
    for frame in frames {
        let mut indices = Vec::with_capacity(pixel_count);
        for pixel in frame.pixels() {
            let color = normalized_rgba(pixel.0);
            let &index = color_to_index.get(&color)?;
            indices.push(index);
        }
        indexed_frames.push(indices);
    }

    Some(Quantized {
        palette,
        frames: indexed_frames,
    })
}

pub fn quantize_frames(
    frames: &[RgbaImage],
    options: QuantizeOptions,
) -> Result<Quantized, CompressionDetail> {
    let first = frames.first().ok_or_else(compression::quantize_no_frames)?;
    let (width, height) = (first.width() as usize, first.height() as usize);
    if frames
        .iter()
        .any(|frame| frame.width() as usize != width || frame.height() as usize != height)
    {
        return Err(compression::quantize_size_mismatch());
    }
    let mut attributes = Attributes::new();
    attributes
        .set_speed(i32::from(options.speed))
        .map_err(compression::quantize_set_speed)?;
    attributes
        .set_quality(options.min_quality, options.max_quality)
        .map_err(compression::quantize_set_quality)?;
    attributes
        .set_max_colors(options.max_colors)
        .map_err(compression::quantize_set_colors)?;
    attributes.set_last_index_transparent(options.last_index_transparent);
    let pixels: Vec<Vec<RGBA>> = frames.iter().map(liq_pixels).collect();

    let mut result = if pixels.len() == 1 {
        let mut image = attributes
            .new_image_borrowed(&pixels[0], width, height, 0.0)
            .map_err(compression::quantize_create_image)?;
        attributes
            .quantize(&mut image)
            .map_err(compression::quantize_run)?
    } else {
        let mut histogram = Histogram::new(&attributes);
        for frame in &pixels {
            let mut image = attributes
                .new_image_borrowed(frame, width, height, 0.0)
                .map_err(compression::quantize_create_image)?;
            histogram
                .add_image(&attributes, &mut image)
                .map_err(compression::quantize_histogram)?;
        }
        histogram
            .quantize(&attributes)
            .map_err(compression::quantize_run)?
    };
    result
        .set_dithering_level(options.dithering)
        .map_err(compression::quantize_dithering)?;

    let mut palette: Option<Vec<RGBA>> = None;
    let mut remapped = Vec::with_capacity(pixels.len());
    for frame in &pixels {
        let mut image = attributes
            .new_image_borrowed(frame, width, height, 0.0)
            .map_err(compression::quantize_create_image)?;
        let (frame_palette, indices) = result
            .remapped(&mut image)
            .map_err(compression::quantize_remap)?;
        match &palette {
            None => palette = Some(frame_palette),
            Some(existing) if *existing != frame_palette => {
                return Err(compression::quantize_palette_mismatch());
            }
            Some(_) => {}
        }
        remapped.push(indices);
    }
    Ok(Quantized {
        palette: palette.unwrap_or_default(),
        frames: remapped,
    })
}

pub fn quantize_image(
    image: &RgbaImage,
    min_quality: u8,
    max_quality: u8,
    speed: u8,
    dithering: f32,
) -> Result<(Vec<RGBA>, Vec<u8>), CompressionDetail> {
    let mut quantized = quantize_frames(
        std::slice::from_ref(image),
        QuantizeOptions {
            min_quality,
            max_quality,
            speed,
            dithering,
            max_colors: 256,
            last_index_transparent: false,
        },
    )?;
    let indices = quantized.frames.pop().unwrap_or_default();
    Ok((quantized.palette, indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(shift: u8) -> RgbaImage {
        let mut image = RgbaImage::new(32, 32);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = image::Rgba([
                (x as u8 * 8).wrapping_add(shift),
                (y as u8 * 8),
                ((x + y) as u8 * 4),
                255,
            ]);
        }
        image
    }

    #[test]
    fn frames_share_one_palette() {
        let frames = vec![frame(0), frame(40), frame(90)];
        let quantized = quantize_frames(
            &frames,
            QuantizeOptions {
                min_quality: 0,
                max_quality: 100,
                speed: 1,
                dithering: 0.0,
                max_colors: 256,
                last_index_transparent: false,
            },
        )
        .unwrap();
        assert_eq!(quantized.frames.len(), 3);
        assert!(quantized.palette.len() <= 256);
        for indices in &quantized.frames {
            assert_eq!(indices.len(), 32 * 32);
            assert!(indices
                .iter()
                .all(|&i| (i as usize) < quantized.palette.len()));
        }
    }

    #[test]
    fn colour_cap_is_respected() {
        let quantized = quantize_frames(
            &[frame(0)],
            QuantizeOptions {
                min_quality: 0,
                max_quality: 100,
                speed: 2,
                dithering: 1.0,
                max_colors: 255,
                last_index_transparent: false,
            },
        )
        .unwrap();
        assert!(quantized.palette.len() <= 255);
        assert_eq!(quantized.frames[0].len(), 32 * 32);
    }

    #[test]
    fn invalid_speed_returns_error() {
        let err = quantize_image(&frame(0), 0, 100, 0, 1.0).unwrap_err();
        assert!(err
            .render(crate::i18n::Lang::En)
            .contains("Failed to set the speed level"));
    }

    #[test]
    fn lossless_palette_extracts_low_color_and_merges_hidden_transparent_rgb() {
        let mut img = RgbaImage::new(16, 16);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = if x < 4 {
                image::Rgba([(x * 50) as u8, (y * 15) as u8, 200, 0])
            } else if x < 8 {
                image::Rgba([200, 40, 80, 128])
            } else {
                image::Rgba([10, 180, 90, 255])
            };
        }
        let extracted = extract_lossless_palette(&[img.clone()], 256).unwrap();
        assert_eq!(extracted.palette.len(), 3);
        assert!(extracted.palette[0].a < 255);
        assert!(extracted.palette[1].a < 255);
        assert_eq!(extracted.palette[2].a, 255);
        for (pixel, &index) in img.pixels().zip(&extracted.frames[0]) {
            let mapped = extracted.palette[index as usize];
            assert_eq!(mapped.a, pixel[3]);
            if pixel[3] > 0 {
                assert_eq!(
                    [mapped.r, mapped.g, mapped.b],
                    [pixel[0], pixel[1], pixel[2]]
                );
            }
        }
    }

    #[test]
    fn lossless_palette_returns_none_above_limit() {
        let mut img = RgbaImage::new(32, 16);
        for (idx, pixel) in img.pixels_mut().enumerate() {
            *pixel = image::Rgba([(idx % 256) as u8, ((idx / 256) * 40) as u8, 100, 255]);
        }
        assert!(extract_lossless_palette(&[img], 256).is_none());
    }
}
