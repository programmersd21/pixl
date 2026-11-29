//! typed image representation with checked dimensions and bounded allocation.

use std::fmt;

/// error produced when an image cannot be constructed or addressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// the requested pixel count exceeds the configured limit.
    LimitExceeded {
        /// requested pixel count.
        pixels: u64,
        /// configured pixel limit.
        limit: u64,
    },
    /// a dimension exceeds the configured dimension limit.
    DimensionExceeded {
        /// offending width or height.
        dimension: u32,
        /// configured dimension limit.
        limit: u32,
    },
    /// an image dimension is zero.
    ZeroDimension,
    /// width or height arithmetic overflowed.
    Overflow,
    /// a pixel buffer does not match the declared dimensions.
    LengthMismatch {
        /// required byte length.
        expected: usize,
        /// supplied byte length.
        actual: usize,
    },
    /// a coordinate lies outside the image.
    OutOfBounds,
    /// the pixel format does not support the requested operation.
    UnsupportedFormat,
    /// memory allocation failed.
    AllocationFailed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LimitExceeded { pixels, limit } => {
                write!(f, "image of {pixels} pixels exceeds limit of {limit}")
            }
            Self::DimensionExceeded { dimension, limit } => {
                write!(f, "dimension {dimension} exceeds limit of {limit}")
            }
            Self::ZeroDimension => write!(f, "image dimensions must be positive"),
            Self::Overflow => write!(f, "dimension arithmetic overflow"),
            Self::LengthMismatch { expected, actual } => {
                write!(f, "expected {expected} bytes, got {actual}")
            }
            Self::OutOfBounds => write!(f, "pixel coordinate out of bounds"),
            Self::UnsupportedFormat => write!(f, "unsupported pixel format"),
            Self::AllocationFailed => write!(f, "image allocation failed"),
        }
    }
}

impl std::error::Error for Error {}

/// number of bytes per pixel for each supported format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// 8-bit rgb.
    Rgb8,
    /// 8-bit rgba.
    Rgba8,
    /// 8-bit luminance.
    L8,
    /// 8-bit luminance and alpha.
    La8,
}

impl PixelFormat {
    /// bytes occupied by one pixel.
    pub const fn channels(self) -> usize {
        match self {
            Self::L8 => 1,
            Self::La8 => 2,
            Self::Rgb8 => 3,
            Self::Rgba8 => 4,
        }
    }

    /// whether this format carries an alpha channel.
    pub const fn has_alpha(self) -> bool {
        matches!(self, Self::Rgba8 | Self::La8)
    }
}

/// limits applied to untrusted images before allocation.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// maximum allowed width and height.
    pub max_dimension: u32,
    /// maximum allowed pixel count.
    pub max_pixels: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_dimension: 65_535,
            max_pixels: 268_435_456,
        }
    }
}

/// a contiguous, typed, 8-bit image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    format: PixelFormat,
    data: Vec<u8>,
}

impl Image {
    /// creates a zeroed image, enforcing `limits` before allocation.
    pub fn new(
        width: u32,
        height: u32,
        format: PixelFormat,
        limits: Limits,
    ) -> Result<Self, Error> {
        let len = checked_len(width, height, format, limits)?;
        let mut data = Vec::new();
        data.try_reserve_exact(len)
            .map_err(|_| Error::AllocationFailed)?;
        data.resize(len, 0);
        Ok(Self {
            width,
            height,
            format,
            data,
        })
    }

    /// wraps an existing buffer, validating its length against the dimensions.
    pub fn from_data(
        width: u32,
        height: u32,
        format: PixelFormat,
        data: Vec<u8>,
        limits: Limits,
    ) -> Result<Self, Error> {
        let len = checked_len(width, height, format, limits)?;
        if data.len() != len {
            return Err(Error::LengthMismatch {
                expected: len,
                actual: data.len(),
            });
        }
        Ok(Self {
            width,
            height,
            format,
            data,
        })
    }

    /// clones an image while enforcing limits and reporting allocation failure.
    pub fn try_clone(&self, limits: Limits) -> Result<Self, Error> {
        validate_dimensions(self.width, self.height, self.format, limits)?;
        let mut data = Vec::new();
        data.try_reserve_exact(self.data.len())
            .map_err(|_| Error::AllocationFailed)?;
        data.extend_from_slice(&self.data);
        Image::from_data(self.width, self.height, self.format, data, limits)
    }

    /// image width in pixels.
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// image height in pixels.
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// pixel format of the stored data.
    pub const fn format(&self) -> PixelFormat {
        self.format
    }

    /// number of bytes per row.
    pub const fn stride(&self) -> usize {
        self.width as usize * self.format.channels()
    }

    /// contiguous pixel bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    /// mutable contiguous pixel bytes.
    pub fn as_bytes_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// bytes of a single row.
    pub fn row(&self, y: u32) -> Option<&[u8]> {
        if y >= self.height {
            return None;
        }
        let stride = self.stride();
        let start = (y as usize).checked_mul(stride)?;
        self.data.get(start..start + stride)
    }

    /// mutable bytes of a single row.
    pub fn row_mut(&mut self, y: u32) -> Option<&mut [u8]> {
        if y >= self.height {
            return None;
        }
        let stride = self.stride();
        let start = (y as usize).checked_mul(stride)?;
        let end = start + stride;
        self.data.get_mut(start..end)
    }

    /// bytes of one pixel.
    pub fn pixel(&self, x: u32, y: u32) -> Option<&[u8]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let channels = self.format.channels();
        let start = (y as usize)
            .checked_mul(self.stride())?
            .checked_add((x as usize).checked_mul(channels)?)?;
        self.data.get(start..start + channels)
    }

    /// converts to rgb8, compositing alpha onto white.
    pub fn to_rgb8_on_white(&self) -> Self {
        self.try_to_rgb8_on_white(Limits {
            max_dimension: u32::MAX,
            max_pixels: u64::MAX,
        })
        .expect("rgb conversion allocation failed")
    }

    /// converts to rgb8, enforcing caller-supplied limits and reporting allocation failure.
    pub fn try_to_rgb8_on_white(&self, limits: Limits) -> Result<Self, Error> {
        let mut out = Image::new(self.width, self.height, PixelFormat::Rgb8, limits)?;
        for y in 0..self.height {
            let src = self.row(y).ok_or(Error::OutOfBounds)?;
            let dst = out.row_mut(y).ok_or(Error::OutOfBounds)?;
            match self.format {
                PixelFormat::Rgb8 => dst.copy_from_slice(src),
                PixelFormat::Rgba8 => {
                    for (src, dst) in src
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(dst.as_chunks_mut::<3>().0.iter_mut())
                    {
                        let alpha = u16::from(src[3]);
                        for channel in 0..3 {
                            let value = u16::from(src[channel]) * alpha + 255 * (255 - alpha);
                            dst[channel] = (value / 255) as u8;
                        }
                    }
                }
                PixelFormat::L8 => {
                    for (src, dst) in src.iter().zip(dst.as_chunks_mut::<3>().0.iter_mut()) {
                        dst.fill(*src);
                    }
                }
                PixelFormat::La8 => {
                    for (src, dst) in src
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .zip(dst.as_chunks_mut::<3>().0.iter_mut())
                    {
                        let luminance = u16::from(src[0]);
                        let alpha = u16::from(src[1]);
                        let value = (luminance * alpha + 255 * (255 - alpha)) / 255;
                        dst.fill(value as u8);
                    }
                }
            }
        }
        Ok(out)
    }

    /// converts to rgba8, expanding grayscale and adding opaque alpha.
    pub fn to_rgba8(&self) -> Self {
        self.try_to_rgba8(Limits {
            max_dimension: u32::MAX,
            max_pixels: u64::MAX,
        })
        .expect("rgba conversion allocation failed")
    }

    /// converts to rgba8 while enforcing limits and reporting allocation failure.
    pub fn try_to_rgba8(&self, limits: Limits) -> Result<Self, Error> {
        validate_dimensions(self.width, self.height, PixelFormat::Rgba8, limits)?;
        if self.format == PixelFormat::Rgba8 {
            let mut data = Vec::new();
            data.try_reserve_exact(self.data.len())
                .map_err(|_| Error::AllocationFailed)?;
            data.extend_from_slice(&self.data);
            return Image::from_data(self.width, self.height, PixelFormat::Rgba8, data, limits);
        }
        let mut out = Image::new(self.width, self.height, PixelFormat::Rgba8, limits)?;
        for y in 0..self.height {
            let src = self.row(y).ok_or(Error::OutOfBounds)?;
            let dst = out.row_mut(y).ok_or(Error::OutOfBounds)?;
            match self.format {
                PixelFormat::Rgb8 => {
                    for (src, dst) in src
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
                    {
                        dst[..3].copy_from_slice(src);
                        dst[3] = 255;
                    }
                }
                PixelFormat::L8 => {
                    for (src, dst) in src.iter().zip(dst.as_chunks_mut::<4>().0.iter_mut()) {
                        dst[..3].fill(*src);
                        dst[3] = 255;
                    }
                }
                PixelFormat::La8 => {
                    for (src, dst) in src
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
                    {
                        dst[..3].fill(src[0]);
                        dst[3] = src[1];
                    }
                }
                PixelFormat::Rgba8 => unreachable!(),
            }
        }
        Ok(out)
    }
}

/// checks dimensions against `limits` without allocating.
pub fn validate_dimensions(
    width: u32,
    height: u32,
    format: PixelFormat,
    limits: Limits,
) -> Result<(), Error> {
    checked_len(width, height, format, limits).map(|_| ())
}

fn checked_len(
    width: u32,
    height: u32,
    format: PixelFormat,
    limits: Limits,
) -> Result<usize, Error> {
    if width == 0 || height == 0 {
        return Err(Error::ZeroDimension);
    }
    if width > limits.max_dimension || height > limits.max_dimension {
        return Err(Error::DimensionExceeded {
            dimension: width.max(height),
            limit: limits.max_dimension,
        });
    }
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(Error::Overflow)?;
    if pixels > limits.max_pixels {
        return Err(Error::LimitExceeded {
            pixels,
            limit: limits.max_pixels,
        });
    }
    let len = usize::try_from(pixels)
        .ok()
        .and_then(|p| p.checked_mul(format.channels()))
        .ok_or(Error::Overflow)?;
    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_dimensions() {
        assert_eq!(
            Image::new(0, 4, PixelFormat::Rgba8, Limits::default()),
            Err(Error::ZeroDimension)
        );
        assert_eq!(
            Image::from_data(4, 0, PixelFormat::Rgba8, vec![], Limits::default()),
            Err(Error::ZeroDimension)
        );
    }

    #[test]
    fn creates_zeroed_image() {
        let img = Image::new(3, 2, PixelFormat::Rgb8, Limits::default()).unwrap();
        assert_eq!(img.as_bytes().len(), 18);
        assert_eq!(img.stride(), 9);
        assert!(img.as_bytes().iter().all(|b| *b == 0));
    }

    #[test]
    fn rejects_excessive_dimensions() {
        let limits = Limits {
            max_dimension: 10,
            max_pixels: 100,
        };
        assert_eq!(
            Image::new(11, 1, PixelFormat::Rgb8, limits),
            Err(Error::DimensionExceeded {
                dimension: 11,
                limit: 10
            })
        );
    }

    #[test]
    fn dimension_error_reports_the_dimension() {
        let limits = Limits {
            max_dimension: 10,
            max_pixels: 1_000,
        };
        let err = Image::new(1, 12, PixelFormat::Rgb8, limits).unwrap_err();
        assert_eq!(err.to_string(), "dimension 12 exceeds limit of 10");
    }

    #[test]
    fn rejects_excessive_pixels() {
        let limits = Limits {
            max_dimension: 100,
            max_pixels: 50,
        };
        assert!(matches!(
            Image::new(10, 6, PixelFormat::Rgb8, limits),
            Err(Error::LimitExceeded { .. })
        ));
    }

    #[test]
    fn validates_buffer_length() {
        let err =
            Image::from_data(2, 2, PixelFormat::Rgb8, vec![0; 11], Limits::default()).unwrap_err();
        assert_eq!(
            err,
            Error::LengthMismatch {
                expected: 12,
                actual: 11
            }
        );
    }

    #[test]
    fn row_and_pixel_access() {
        let data: Vec<u8> = (0..12).collect();
        let img = Image::from_data(2, 2, PixelFormat::Rgb8, data, Limits::default()).unwrap();
        assert_eq!(img.row(1), Some(&[6, 7, 8, 9, 10, 11][..]));
        assert_eq!(img.pixel(1, 0), Some(&[3, 4, 5][..]));
        assert_eq!(img.pixel(2, 0), None);
    }

    #[test]
    fn fallible_clone_enforces_limits() {
        let image = Image::new(2, 2, PixelFormat::Rgb8, Limits::default()).unwrap();
        let limits = Limits { max_dimension: 1, max_pixels: 1 };
        assert!(matches!(
            image.try_clone(limits),
            Err(Error::DimensionExceeded { .. })
        ));
    }

    #[test]
    fn fallible_conversion_enforces_limits() {
        let image = Image::new(2, 2, PixelFormat::Rgb8, Limits::default()).unwrap();
        let limits = Limits { max_dimension: 1, max_pixels: 1 };
        assert_eq!(
            image.try_to_rgba8(limits),
            Err(Error::DimensionExceeded {
                dimension: 2,
                limit: 1
            })
        );
    }

    #[test]
    fn converts_la8_to_rgb_on_white() {
        let image = Image::from_data(
            1,
            1,
            PixelFormat::La8,
            vec![100, 128],
            Limits::default(),
        )
        .unwrap();
        let rgb = image.try_to_rgb8_on_white(Limits::default()).unwrap();
        assert_eq!(rgb.as_bytes(), &[177, 177, 177]);
    }

    #[test]
    fn converts_l8_to_rgba8() {
        let img = Image::from_data(2, 1, PixelFormat::L8, vec![10, 20], Limits::default()).unwrap();
        let rgba = img.to_rgba8();
        assert_eq!(rgba.as_bytes(), &[10, 10, 10, 255, 20, 20, 20, 255]);
    }

    #[test]
    fn converts_la8_to_rgba8() {
        let img =
            Image::from_data(1, 1, PixelFormat::La8, vec![100, 50], Limits::default()).unwrap();
        assert_eq!(img.to_rgba8().as_bytes(), &[100, 100, 100, 50]);
    }

    #[test]
    fn formats_report_channels_and_alpha() {
        assert_eq!(PixelFormat::Rgb8.channels(), 3);
        assert_eq!(PixelFormat::Rgba8.channels(), 4);
        assert!(!PixelFormat::Rgb8.has_alpha());
        assert!(PixelFormat::Rgba8.has_alpha());
    }
}
