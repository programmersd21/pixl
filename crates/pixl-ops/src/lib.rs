//! image processing operations over contiguous rgba8 images.
//!
//! operations take and return owned images so callers keep explicit control
//! over allocation. large per-row workloads use the bounded rayon pool.

use std::fmt;

use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer, images};
use pixl_core::{Image, Limits, PixelFormat, validate_dimensions};
use rayon::prelude::*;

/// operation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// an argument was invalid.
    InvalidArgument(String),
    /// an image allocation exceeded the configured limits.
    Limit(pixl_core::Error),
    /// a resize operation failed.
    Resize(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(msg) => write!(f, "invalid argument: {msg}"),
            Self::Limit(err) => write!(f, "image limit exceeded: {err}"),
            Self::Resize(msg) => write!(f, "resize failed: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

fn require_rgba(image: &Image) -> Result<(), Error> {
    if image.format() != PixelFormat::Rgba8 {
        return Err(Error::InvalidArgument("expected rgba8 image".into()));
    }
    Ok(())
}

fn empty_like(width: u32, height: u32, limits: Limits) -> Result<Image, Error> {
    Image::new(width, height, PixelFormat::Rgba8, limits).map_err(Error::Limit)
}

/// resizing filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// nearest neighbour.
    Nearest,
    /// bilinear convolution.
    Bilinear,
    /// bicubic (catmull-rom) convolution.
    Bicubic,
    /// lanczos3 convolution.
    Lanczos3,
}

impl Filter {
    fn alg(self) -> ResizeAlg {
        match self {
            Self::Nearest => ResizeAlg::Nearest,
            Self::Bilinear => ResizeAlg::Convolution(FilterType::Bilinear),
            Self::Bicubic => ResizeAlg::Convolution(FilterType::CatmullRom),
            Self::Lanczos3 => ResizeAlg::Convolution(FilterType::Lanczos3),
        }
    }
}

/// resizes an image, preserving aspect ratio when one dimension is zero.
pub fn resize(
    image: &Image,
    width: u32,
    height: u32,
    filter: Filter,
    limits: Limits,
) -> Result<Image, Error> {
    require_rgba(image)?;
    validate_dimensions(image.width(), image.height(), PixelFormat::Rgba8, limits)
        .map_err(Error::Limit)?;
    let (width, height) = resolve_dimensions(image.width(), image.height(), width, height)?;
    validate_dimensions(width, height, PixelFormat::Rgba8, limits).map_err(Error::Limit)?;
    let mut src = images::Image::new(image.width(), image.height(), PixelType::U8x4);
    src.buffer_mut().copy_from_slice(image.as_bytes());
    for pixel in src.buffer_mut().as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
    let mut dst = images::Image::new(width, height, PixelType::U8x4);
    let options = ResizeOptions::new()
        .resize_alg(filter.alg())
        .use_alpha(false);
    let mut resizer = Resizer::new();
    resizer
        .resize(&src, &mut dst, &options)
        .map_err(|e| Error::Resize(e.to_string()))?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(dst.buffer().len())
        .map_err(|_| Error::Limit(pixl_core::Error::AllocationFailed))?;
    pixels.extend_from_slice(dst.buffer());
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha == 0 {
            pixel[..3].fill(0);
        } else {
            for channel in &mut pixel[..3] {
                let value = u16::from(*channel) * 255 + alpha / 2;
                *channel = value.checked_div(alpha).unwrap_or(0).min(255) as u8;
            }
        }
    }
    let out = Image::from_data(width, height, PixelFormat::Rgba8, pixels, limits)
        .map_err(Error::Limit)?;
    Ok(out)
}

fn resolve_dimensions(src_w: u32, src_h: u32, req_w: u32, req_h: u32) -> Result<(u32, u32), Error> {
    match (req_w, req_h) {
        (0, 0) => Err(Error::InvalidArgument("one dimension must be set".into())),
        (w, 0) => {
            let h = (u64::from(src_h) * u64::from(w))
                .checked_div(u64::from(src_w))
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| Error::InvalidArgument("dimension overflow".into()))?;
            Ok((w, h.max(1)))
        }
        (0, h) => {
            let w = (u64::from(src_w) * u64::from(h))
                .checked_div(u64::from(src_h))
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| Error::InvalidArgument("dimension overflow".into()))?;
            Ok((w.max(1), h))
        }
        (w, h) => Ok((w, h)),
    }
}

/// crops a region, offset from the top-left corner.
pub fn crop(
    image: &Image,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    limits: Limits,
) -> Result<Image, Error> {
    require_rgba(image)?;
    validate_dimensions(image.width(), image.height(), PixelFormat::Rgba8, limits)
        .map_err(Error::Limit)?;
    let x64 = u64::from(x);
    let y64 = u64::from(y);
    if x64 + u64::from(width) > u64::from(image.width())
        || y64 + u64::from(height) > u64::from(image.height())
    {
        return Err(Error::InvalidArgument("crop region outside image".into()));
    }
    let mut out = empty_like(width, height, limits)?;
    let stride = width as usize * 4;
    for row in 0..height {
        let src_row = (y + row) as usize * image.stride() + x as usize * 4;
        out.as_bytes_mut()[row as usize * stride..(row as usize + 1) * stride]
            .copy_from_slice(&image.as_bytes()[src_row..src_row + stride]);
    }
    Ok(out)
}

/// rotation angle in clockwise degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    /// 90 degrees clockwise.
    D90,
    /// 180 degrees.
    D180,
    /// 270 degrees clockwise.
    D270,
}

impl Rotation {
    /// parses an angle, normalising modulo 360.
    pub fn from_degrees(degrees: i32) -> Option<Self> {
        match degrees.rem_euclid(360) {
            90 => Some(Self::D90),
            180 => Some(Self::D180),
            270 => Some(Self::D270),
            _ => None,
        }
    }
}

/// rotates an image by a multiple of 90 degrees.
pub fn rotate(image: &Image, rotation: Rotation, limits: Limits) -> Result<Image, Error> {
    require_rgba(image)?;
    let (w, h) = (image.width(), image.height());
    let (nw, nh) = match rotation {
        Rotation::D90 | Rotation::D270 => (h, w),
        Rotation::D180 => (w, h),
    };
    let mut out = empty_like(nw, nh, limits)?;
    let src = image.as_bytes();
    let dst = out.as_bytes_mut();
    match rotation {
        Rotation::D90 => {
            for y in 0..h {
                for x in 0..w {
                    let s = (y as usize * w as usize + x as usize) * 4;
                    let d = ((w - 1 - x) as usize * h as usize + y as usize) * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
        }
        Rotation::D270 => {
            for y in 0..h {
                for x in 0..w {
                    let s = (y as usize * w as usize + x as usize) * 4;
                    let d = (x as usize * h as usize + (h - 1 - y) as usize) * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
        }
        Rotation::D180 => {
            for (chunk, target) in src
                .as_chunks::<4>()
                .0
                .iter()
                .rev()
                .zip(dst.as_chunks_mut::<4>().0.iter_mut())
            {
                target.copy_from_slice(chunk);
            }
        }
    }
    Ok(out)
}

/// flip direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// mirror across the vertical axis.
    Horizontal,
    /// mirror across the horizontal axis.
    Vertical,
}

/// flips an image horizontally or vertically.
pub fn flip(image: &Image, direction: Direction, limits: Limits) -> Result<Image, Error> {
    require_rgba(image)?;
    let (w, h) = (image.width(), image.height());
    let mut out = empty_like(w, h, limits)?;
    let src = image.as_bytes();
    let dst = out.as_bytes_mut();
    match direction {
        Direction::Horizontal => {
            for y in 0..h {
                let row_src = y as usize * w as usize * 4;
                let row_dst = row_src;
                for x in 0..w {
                    let s = row_src + x as usize * 4;
                    let d = row_dst + (w - 1 - x) as usize * 4;
                    dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
        }
        Direction::Vertical => {
            for y in 0..h {
                let row_src = y as usize * w as usize * 4;
                let row_dst = (h - 1 - y) as usize * w as usize * 4;
                let len = w as usize * 4;
                dst[row_dst..row_dst + len].copy_from_slice(&src[row_src..row_src + len]);
            }
        }
    }
    Ok(out)
}

/// converts to grayscale, preserving alpha.
pub fn grayscale(image: &Image, limits: Limits) -> Result<Image, Error> {
    require_rgba(image)?;
    let mut out = empty_like(image.width(), image.height(), limits)?;
    out.as_bytes_mut()
        .par_chunks_exact_mut(4)
        .zip(image.as_bytes().par_chunks_exact(4))
        .for_each(|(dst, src)| {
            let luma = luma(src[0], src[1], src[2]);
            dst[0] = luma;
            dst[1] = luma;
            dst[2] = luma;
            dst[3] = src[3];
        });
    Ok(out)
}

fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((u16::from(r) * 54 + u16::from(g) * 183 + u16::from(b) * 19 + 128) / 256) as u8
}

/// adjusts brightness by adding `amount` to each color channel.
pub fn brightness(image: &Image, amount: i16, limits: Limits) -> Result<Image, Error> {
    if !(-255..=255).contains(&amount) {
        return Err(Error::InvalidArgument(
            "brightness must be -255..255".into(),
        ));
    }
    map_channels(image, limits, |v, _| {
        clamp_i16(i32::from(v) + i32::from(amount))
    })
}

/// adjusts contrast: factor ranges from -255 to 255.
pub fn contrast(image: &Image, factor: i16, limits: Limits) -> Result<Image, Error> {
    if !(-255..=255).contains(&factor) {
        return Err(Error::InvalidArgument("contrast must be -255..255".into()));
    }
    let f = (259.0 * (f64::from(factor) + 255.0)) / (255.0 * (259.0 - f64::from(factor)));
    map_channels(image, limits, |v, _| {
        let value = f * (f64::from(v) - 128.0) + 128.0;
        value.round().clamp(0.0, 255.0) as u8
    })
}

/// applies gamma correction; `gamma` is in hundredths (e.g. 220 = 2.2).
pub fn gamma(image: &Image, gamma: u32, limits: Limits) -> Result<Image, Error> {
    if gamma == 0 {
        return Err(Error::InvalidArgument("gamma must be positive".into()));
    }
    let g = gamma as f64 / 100.0;
    let inv = 1.0 / g;
    let table: Vec<u8> = (0..256)
        .map(|v| {
            ((v as f64 / 255.0).powf(inv) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        })
        .collect();
    map_channels(image, limits, |v, _| table[v as usize])
}

fn map_channels<F>(image: &Image, limits: Limits, f: F) -> Result<Image, Error>
where
    F: Fn(u8, usize) -> u8 + Send + Sync,
{
    require_rgba(image)?;
    let mut out = empty_like(image.width(), image.height(), limits)?;
    out.as_bytes_mut()
        .par_chunks_exact_mut(4)
        .zip(image.as_bytes().par_chunks_exact(4))
        .for_each(|(dst, src)| {
            for c in 0..3 {
                dst[c] = f(src[c], c);
            }
            dst[3] = src[3];
        });
    Ok(out)
}

fn clamp_i16(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// creates Gaussian blur weights, normalised and truncated at 3 sigma.
fn gaussian_weights(sigma: f64) -> Vec<f64> {
    let radius = (3.0 * sigma).ceil() as i32;
    let mut weights: Vec<f64> = (-radius..=radius)
        .map(|i| (-f64::from(i * i) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f64 = weights.iter().sum();
    for w in &mut weights {
        *w /= sum;
    }
    weights
}

/// applies a separable Gaussian blur with the given sigma.
pub fn gaussian_blur(image: &Image, sigma: f64, limits: Limits) -> Result<Image, Error> {
    require_rgba(image)?;
    validate_dimensions(image.width(), image.height(), PixelFormat::Rgba8, limits)
        .map_err(Error::Limit)?;
    if !sigma.is_finite() || !(0.01..=100.0).contains(&sigma) {
        return Err(Error::InvalidArgument(
            "sigma must be finite and between 0.01 and 100".into(),
        ));
    }
    let weights = gaussian_weights(sigma);
    let radius = (weights.len() / 2) as i32;
    let (w, h) = (image.width(), image.height());
    let src = image.as_bytes();

    let row_len = w as usize * 4;
    let mut horizontal = Vec::new();
    horizontal
        .try_reserve_exact(src.len())
        .map_err(|_| Error::Limit(pixl_core::Error::AllocationFailed))?;
    horizontal.resize(src.len(), 0);
    horizontal
        .par_chunks_mut(row_len)
        .enumerate()
        .for_each(|(y, dst_row)| {
            let src_row = &src[y * row_len..(y + 1) * row_len];
            for x in 0..w {
                let mut acc = [0.0; 4];
                for (k, weight) in weights.iter().enumerate() {
                    let sx = (i64::from(x) + k as i64 - i64::from(radius))
                        .clamp(0, i64::from(w) - 1) as usize;
                    let offset = sx * 4;
                    let alpha = f64::from(src_row[offset + 3]) / 255.0;
                    for c in 0..3 {
                        acc[c] += f64::from(src_row[offset + c]) * alpha * weight;
                    }
                    acc[3] += f64::from(src_row[offset + 3]) * weight;
                }
                let d = x as usize * 4;
                for c in 0..4 {
                    dst_row[d + c] = acc[c].round().clamp(0.0, 255.0) as u8;
                }
            }
        });

    let mut out = empty_like(w, h, limits)?;
    out.as_bytes_mut()
        .par_chunks_mut(w as usize * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w as usize {
                let mut acc = [0.0; 4];
                for (k, weight) in weights.iter().enumerate() {
                    let sy = (y as i64 + k as i64 - i64::from(radius)).clamp(0, i64::from(h) - 1)
                        as usize;
                    let offset = sy * w as usize * 4 + x * 4;
                    for c in 0..4 {
                        acc[c] += f64::from(horizontal[offset + c]) * weight;
                    }
                }
                let d = x * 4;
                let alpha = acc[3].clamp(0.0, 255.0);
                row[d + 3] = alpha.round() as u8;
                if alpha == 0.0 {
                    row[d..d + 3].fill(0);
                } else {
                    for c in 0..3 {
                        row[d + c] = (acc[c] * 255.0 / alpha).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        });
    Ok(out)
}

/// sharpens an image using an unsharp mask.
pub fn sharpen(image: &Image, sigma: f64, amount: f64, limits: Limits) -> Result<Image, Error> {
    require_rgba(image)?;
    if !(0.0..=10.0).contains(&amount) {
        return Err(Error::InvalidArgument("amount must be 0..10".into()));
    }
    let blurred = gaussian_blur(image, sigma, limits)?;
    let mut out = empty_like(image.width(), image.height(), limits)?;
    out.as_bytes_mut()
        .par_chunks_exact_mut(4)
        .zip(image.as_bytes().par_chunks_exact(4))
        .zip(blurred.as_bytes().par_chunks_exact(4))
        .for_each(|((dst, src), blur)| {
            for c in 0..3 {
                let value =
                    f64::from(src[c]) + amount * f64::from(src[c]) - amount * f64::from(blur[c]);
                dst[c] = value.round().clamp(0.0, 255.0) as u8;
            }
            dst[3] = src[3];
        });
    Ok(out)
}

/// composites `overlay` on top of `base` using source-over alpha blending.
pub fn composite(
    base: &Image,
    overlay: &Image,
    x: i64,
    y: i64,
    limits: Limits,
) -> Result<Image, Error> {
    require_rgba(base)?;
    require_rgba(overlay)?;
    validate_dimensions(base.width(), base.height(), PixelFormat::Rgba8, limits)
        .map_err(Error::Limit)?;
    validate_dimensions(
        overlay.width(),
        overlay.height(),
        PixelFormat::Rgba8,
        limits,
    )
    .map_err(Error::Limit)?;
    let mut out = base.try_clone(limits).map_err(Error::Limit)?;
    let bw = base.width() as i64;
    let bh = base.height() as i64;
    let ow = overlay.width() as i64;
    let oh = overlay.height() as i64;
    for oy in 0..oh {
        for ox in 0..ow {
            let Some(dx) = x.checked_add(ox) else {
                continue;
            };
            let Some(dy) = y.checked_add(oy) else {
                continue;
            };
            if dx < 0 || dy < 0 || dx >= bw || dy >= bh {
                continue;
            }
            let s = (oy * ow + ox) as usize * 4;
            let d = (dy * bw + dx) as usize * 4;
            blend_pixel(
                &mut out.as_bytes_mut()[d..d + 4],
                &overlay.as_bytes()[s..s + 4],
            );
        }
    }
    Ok(out)
}

fn blend_pixel(dst: &mut [u8], src: &[u8]) {
    let sa = f64::from(src[3]) / 255.0;
    let da = f64::from(dst[3]) / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a == 0.0 {
        dst.fill(0);
        return;
    }
    for c in 0..3 {
        let value = (f64::from(src[c]) * sa + f64::from(dst[c]) * da * (1.0 - sa)) / out_a;
        dst[c] = value.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// append direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// place images side by side.
    Horizontal,
    /// place images one above the other.
    Vertical,
}

/// appends two images along an axis.
pub fn append(base: &Image, other: &Image, axis: Axis, limits: Limits) -> Result<Image, Error> {
    require_rgba(base)?;
    require_rgba(other)?;
    let (width, height) = match axis {
        Axis::Horizontal => (
            base.width()
                .checked_add(other.width())
                .ok_or_else(|| Error::InvalidArgument("appended width overflows".into()))?,
            base.height().max(other.height()),
        ),
        Axis::Vertical => (
            base.width().max(other.width()),
            base.height()
                .checked_add(other.height())
                .ok_or_else(|| Error::InvalidArgument("appended height overflows".into()))?,
        ),
    };
    let mut out = empty_like(width, height, limits)?;
    out.as_bytes_mut().fill(0);
    let dst_stride = width as usize * 4;
    match axis {
        Axis::Horizontal => {
            for (source, x_offset) in [(base, 0usize), (other, base.width() as usize)] {
                for y in 0..source.height() as usize {
                    let s = y * source.stride();
                    let d = y * dst_stride + x_offset * 4;
                    out.as_bytes_mut()[d..d + source.stride()]
                        .copy_from_slice(&source.as_bytes()[s..s + source.stride()]);
                }
            }
        }
        Axis::Vertical => {
            for (source, y_offset) in [(base, 0usize), (other, base.height() as usize)] {
                for y in 0..source.height() as usize {
                    let s = y * source.stride();
                    let d = (y + y_offset) * dst_stride;
                    out.as_bytes_mut()[d..d + source.stride()]
                        .copy_from_slice(&source.as_bytes()[s..s + source.stride()]);
                }
            }
        }
    }
    Ok(out)
}

/// creates a horizontal linear gradient between two rgba colours.
pub fn gradient(
    width: u32,
    height: u32,
    start: [u8; 4],
    end: [u8; 4],
    limits: Limits,
) -> Result<Image, Error> {
    if width == 0 || height == 0 {
        return Err(Error::InvalidArgument(
            "gradient dimensions must be positive".into(),
        ));
    }
    let mut out = empty_like(width, height, limits)?;
    let denom = if width > 1 { width - 1 } else { 1 };
    for x in 0..width {
        let t = f64::from(x) / f64::from(denom);
        let mut px = [0u8; 4];
        for c in 0..4 {
            px[c] = ((f64::from(start[c]) * (1.0 - t) + f64::from(end[c]) * t).round()) as u8;
        }
        for y in 0..height {
            let d = (y as usize * width as usize + x as usize) * 4;
            out.as_bytes_mut()[d..d + 4].copy_from_slice(&px);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, px: [u8; 4]) -> Image {
        let mut img = Image::new(w, h, PixelFormat::Rgba8, Limits::default()).unwrap();
        for chunk in img.as_bytes_mut().as_chunks_mut::<4>().0.iter_mut() {
            chunk.copy_from_slice(&px);
        }
        img
    }

    #[test]
    fn resize_changes_dimensions() {
        let img = solid(4, 4, [255, 0, 0, 255]);
        let out = resize(&img, 8, 2, Filter::Bilinear, Limits::default()).unwrap();
        assert_eq!((out.width(), out.height()), (8, 2));
    }

    #[test]
    fn resize_enforces_limits() {
        let img = solid(2, 2, [0, 0, 0, 255]);
        let limits = Limits {
            max_dimension: 8,
            max_pixels: 16,
        };
        assert!(resize(&img, 9, 9, Filter::Nearest, limits).is_err());
    }

    #[test]
    fn resize_enforces_source_limits() {
        let img = solid(4, 4, [0, 0, 0, 255]);
        let limits = Limits {
            max_dimension: 2,
            max_pixels: 4,
        };
        assert!(resize(&img, 1, 1, Filter::Nearest, limits).is_err());
    }

    #[test]
    fn resize_preserves_aspect() {
        let img = solid(4, 2, [0, 0, 0, 255]);
        let out = resize(&img, 8, 0, Filter::Nearest, Limits::default()).unwrap();
        assert_eq!((out.width(), out.height()), (8, 4));
    }

    #[test]
    fn crop_extracts_region() {
        let img = solid(4, 4, [10, 20, 30, 255]);
        let out = crop(&img, 1, 1, 2, 2, Limits::default()).unwrap();
        assert_eq!((out.width(), out.height()), (2, 2));
        assert_eq!(out.pixel(0, 0), Some(&[10, 20, 30, 255][..]));
    }

    #[test]
    fn crop_rejects_out_of_bounds() {
        let img = solid(2, 2, [0, 0, 0, 255]);
        assert!(crop(&img, 1, 1, 2, 2, Limits::default()).is_err());
    }

    #[test]
    fn rotate_90_moves_pixels() {
        let mut img = solid(2, 1, [0, 0, 0, 255]);
        img.as_bytes_mut()[..4].copy_from_slice(&[1, 2, 3, 255]);
        img.as_bytes_mut()[4..8].copy_from_slice(&[4, 5, 6, 255]);
        let out = rotate(&img, Rotation::D90, Limits::default()).unwrap();
        assert_eq!((out.width(), out.height()), (1, 2));
        assert_eq!(out.pixel(0, 0), Some(&[4, 5, 6, 255][..]));
        assert_eq!(out.pixel(0, 1), Some(&[1, 2, 3, 255][..]));
    }

    #[test]
    fn rotate_180_reverses() {
        let mut img = solid(2, 1, [0, 0, 0, 255]);
        img.as_bytes_mut()[..4].copy_from_slice(&[1, 2, 3, 255]);
        img.as_bytes_mut()[4..8].copy_from_slice(&[4, 5, 6, 255]);
        let out = rotate(&img, Rotation::D180, Limits::default()).unwrap();
        assert_eq!(out.pixel(0, 0), Some(&[4, 5, 6, 255][..]));
        assert_eq!(out.pixel(1, 0), Some(&[1, 2, 3, 255][..]));
    }

    #[test]
    fn rotation_parses_degrees() {
        assert_eq!(Rotation::from_degrees(90), Some(Rotation::D90));
        assert_eq!(Rotation::from_degrees(450), Some(Rotation::D90));
        assert_eq!(Rotation::from_degrees(45), None);
    }

    #[test]
    fn flip_horizontal_reverses_row() {
        let mut img = solid(2, 1, [0, 0, 0, 255]);
        img.as_bytes_mut()[..4].copy_from_slice(&[1, 2, 3, 255]);
        img.as_bytes_mut()[4..8].copy_from_slice(&[4, 5, 6, 255]);
        let out = flip(&img, Direction::Horizontal, Limits::default()).unwrap();
        assert_eq!(out.pixel(0, 0), Some(&[4, 5, 6, 255][..]));
        assert_eq!(out.pixel(1, 0), Some(&[1, 2, 3, 255][..]));
    }

    #[test]
    fn grayscale_preserves_alpha() {
        let img = solid(1, 1, [10, 20, 30, 128]);
        let out = grayscale(&img, Limits::default()).unwrap();
        let px = out.pixel(0, 0).unwrap();
        assert_eq!(px[0], px[1]);
        assert_eq!(px[1], px[2]);
        assert_eq!(px[3], 128);
    }

    #[test]
    fn brightness_rejects_out_of_range_amounts() {
        let img = solid(1, 1, [0, 0, 0, 255]);
        assert!(brightness(&img, 256, Limits::default()).is_err());
        assert!(brightness(&img, -256, Limits::default()).is_err());
    }

    #[test]
    fn brightness_clamps() {
        let img = solid(2, 1, [250, 5, 100, 255]);
        let out = brightness(&img, 20, Limits::default()).unwrap();
        assert_eq!(out.pixel(0, 0).unwrap()[0], 255);
        assert_eq!(out.pixel(0, 0).unwrap()[1], 25);
        assert_eq!(out.pixel(0, 0).unwrap()[3], 255);
    }

    #[test]
    fn contrast_changes_midtones() {
        let img = solid(1, 1, [100, 100, 100, 255]);
        let out = contrast(&img, 50, Limits::default()).unwrap();
        assert_ne!(out.pixel(0, 0).unwrap()[0], 100);
        assert_eq!(out.pixel(0, 0).unwrap()[3], 255);
    }

    #[test]
    fn gamma_one_is_identity() {
        let img = solid(1, 1, [100, 150, 200, 255]);
        let out = gamma(&img, 100, Limits::default()).unwrap();
        assert_eq!(out.pixel(0, 0), img.pixel(0, 0));
    }

    #[test]
    fn blur_does_not_bleed_transparent_rgb() {
        let mut img = solid(2, 1, [0, 0, 0, 255]);
        img.as_bytes_mut()[..4].copy_from_slice(&[255, 0, 0, 0]);
        img.as_bytes_mut()[4..8].copy_from_slice(&[0, 0, 255, 255]);
        let out = gaussian_blur(&img, 1.0, Limits::default()).unwrap();
        for pixel in out.as_bytes().as_chunks::<4>().0 {
            if pixel[3] > 0 {
                assert_eq!(pixel[0], 0);
                assert!(pixel[2] > 0);
            }
        }
    }

    #[test]
    fn resize_does_not_bleed_transparent_rgb() {
        let mut img = solid(2, 1, [0, 0, 0, 255]);
        img.as_bytes_mut()[..4].copy_from_slice(&[255, 0, 0, 0]);
        img.as_bytes_mut()[4..8].copy_from_slice(&[0, 0, 255, 255]);
        let out = resize(&img, 8, 1, Filter::Bilinear, Limits::default()).unwrap();
        for pixel in out.as_bytes().as_chunks::<4>().0 {
            if pixel[3] > 0 {
                assert_eq!(pixel[0], 0);
                assert!(pixel[2] > 0);
            }
        }
    }

    #[test]
    fn blur_keeps_solid_colour() {
        let img = solid(3, 3, [100, 120, 140, 255]);
        let out = gaussian_blur(&img, 1.0, Limits::default()).unwrap();
        assert_eq!(out.pixel(1, 1), Some(&[100, 120, 140, 255][..]));
    }

    #[test]
    fn blur_rejects_invalid_sigma() {
        let img = solid(1, 1, [0, 0, 0, 255]);
        assert!(gaussian_blur(&img, 0.0, Limits::default()).is_err());
        assert!(gaussian_blur(&img, f64::NAN, Limits::default()).is_err());
        assert!(gaussian_blur(&img, 1e30, Limits::default()).is_err());
    }

    #[test]
    fn sharpen_keeps_solid_colour() {
        let img = solid(3, 3, [100, 120, 140, 255]);
        let out = sharpen(&img, 1.0, 1.0, Limits::default()).unwrap();
        assert_eq!(out.pixel(1, 1), Some(&[100, 120, 140, 255][..]));
    }

    #[test]
    fn composite_enforces_limits_for_both_images() {
        let base = solid(2, 2, [0, 0, 0, 255]);
        let overlay = solid(1, 1, [0, 0, 0, 255]);
        let limits = Limits {
            max_dimension: 1,
            max_pixels: 1,
        };
        assert!(composite(&base, &overlay, 0, 0, limits).is_err());
        assert!(composite(&overlay, &base, 0, 0, limits).is_err());
    }

    #[test]
    fn composite_transparent_overlay_is_noop() {
        let base = solid(2, 2, [10, 20, 30, 255]);
        let overlay = solid(1, 1, [200, 200, 200, 0]);
        let out = composite(&base, &overlay, 0, 0, Limits::default()).unwrap();
        assert_eq!(out.pixel(0, 0), base.pixel(0, 0));
    }

    #[test]
    fn composite_handles_extreme_offsets_without_overflow() {
        let base = solid(1, 1, [10, 20, 30, 255]);
        let overlay = solid(1, 1, [200, 100, 50, 255]);
        assert!(composite(&base, &overlay, i64::MAX, i64::MAX, Limits::default()).is_ok());
        assert_eq!(
            composite(&base, &overlay, i64::MAX, 0, Limits::default()).unwrap(),
            base
        );
    }

    #[test]
    fn composite_opaque_overlay_replaces() {
        let base = solid(2, 2, [10, 20, 30, 255]);
        let overlay = solid(1, 1, [200, 100, 50, 255]);
        let out = composite(&base, &overlay, 1, 1, Limits::default()).unwrap();
        assert_eq!(out.pixel(1, 1), Some(&[200, 100, 50, 255][..]));
        assert_eq!(out.pixel(0, 0), base.pixel(0, 0));
    }

    #[test]
    fn append_horizontal_combines_widths() {
        let a = solid(2, 1, [1, 1, 1, 255]);
        let b = solid(1, 1, [2, 2, 2, 255]);
        let out = append(&a, &b, Axis::Horizontal, Limits::default()).unwrap();
        assert_eq!((out.width(), out.height()), (3, 1));
        assert_eq!(out.pixel(2, 0), Some(&[2, 2, 2, 255][..]));
    }

    #[test]
    fn append_vertical_combines_heights() {
        let a = solid(1, 2, [1, 1, 1, 255]);
        let b = solid(1, 1, [2, 2, 2, 255]);
        let out = append(&a, &b, Axis::Vertical, Limits::default()).unwrap();
        assert_eq!((out.width(), out.height()), (1, 3));
        assert_eq!(out.pixel(0, 2), Some(&[2, 2, 2, 255][..]));
    }

    #[test]
    fn gradient_interpolates_endpoints() {
        let out = gradient(3, 1, [0, 0, 0, 255], [200, 100, 50, 255], Limits::default()).unwrap();
        assert_eq!(out.pixel(0, 0), Some(&[0, 0, 0, 255][..]));
        assert_eq!(out.pixel(2, 0), Some(&[200, 100, 50, 255][..]));
        assert_eq!(out.pixel(1, 0), Some(&[100, 50, 25, 255][..]));
    }

    #[test]
    fn operations_reject_non_rgba() {
        let img = Image::new(1, 1, PixelFormat::Rgb8, Limits::default()).unwrap();
        assert!(grayscale(&img, Limits::default()).is_err());
        assert!(resize(&img, 2, 2, Filter::Nearest, Limits::default()).is_err());
    }
}
