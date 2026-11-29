//! codec detection, decoding and encoding for pixl.
//!
//! all decoded images are normalised to rgba8 so operations never branch on
//! source format. qoi is handled directly; other formats use the `image` crate.

use std::fmt;
use std::io::Cursor;

use image::ImageReader;
use pixl_core::{Image, Limits, PixelFormat, validate_dimensions};

/// a supported image format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// png.
    Png,
    /// jpeg.
    Jpeg,
    /// webp.
    WebP,
    /// bmp.
    Bmp,
    /// gif.
    Gif,
    /// quite okay image.
    Qoi,
    /// truevision targa.
    Tga,
    /// portable anymap.
    Pnm,
    /// windows icon.
    Ico,
}

impl Format {
    /// selects a format from a file extension (case-insensitive).
    pub fn from_ext(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "webp" => Some(Self::WebP),
            "bmp" => Some(Self::Bmp),
            "gif" => Some(Self::Gif),
            "qoi" => Some(Self::Qoi),
            "tga" => Some(Self::Tga),
            "pnm" | "ppm" => Some(Self::Pnm),
            "ico" => Some(Self::Ico),
            _ => None,
        }
    }

    /// canonical file extension.
    pub const fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
            Self::Bmp => "bmp",
            Self::Gif => "gif",
            Self::Qoi => "qoi",
            Self::Tga => "tga",
            Self::Pnm => "pnm",
            Self::Ico => "ico",
        }
    }

    fn image_format(self) -> Option<image::ImageFormat> {
        match self {
            Self::Png => Some(image::ImageFormat::Png),
            Self::Jpeg => Some(image::ImageFormat::Jpeg),
            Self::WebP => Some(image::ImageFormat::WebP),
            Self::Bmp => Some(image::ImageFormat::Bmp),
            Self::Gif => Some(image::ImageFormat::Gif),
            Self::Qoi => None,
            Self::Tga => Some(image::ImageFormat::Tga),
            Self::Pnm => Some(image::ImageFormat::Pnm),
            Self::Ico => Some(image::ImageFormat::Ico),
        }
    }
}

/// codec error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// the format could not be identified from the input bytes.
    UnknownFormat,
    /// the format is recognised but not supported.
    UnsupportedFormat,
    /// decoding failed.
    Decode(String),
    /// encoding failed.
    Encode(String),
    /// the decoded image exceeded the configured limits.
    Limit(pixl_core::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownFormat => write!(f, "cannot detect image format"),
            Self::UnsupportedFormat => write!(f, "unsupported image format"),
            Self::Decode(msg) => write!(f, "decode failed: {msg}"),
            Self::Encode(msg) => write!(f, "encode failed: {msg}"),
            Self::Limit(err) => write!(f, "image limit exceeded: {err}"),
        }
    }
}

impl std::error::Error for Error {}

const QOI_MAGIC: &[u8; 4] = b"qoif";

/// detects formats with signatures; use `decode_with_format` for formats such as TGA without magic bytes.
pub fn detect(bytes: &[u8]) -> Option<Format> {
    if bytes.len() >= 4 && &bytes[..4] == QOI_MAGIC {
        return Some(Format::Qoi);
    }
    match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => Some(Format::Png),
        Ok(image::ImageFormat::Jpeg) => Some(Format::Jpeg),
        Ok(image::ImageFormat::WebP) => Some(Format::WebP),
        Ok(image::ImageFormat::Bmp) => Some(Format::Bmp),
        Ok(image::ImageFormat::Gif) => Some(Format::Gif),
        Ok(image::ImageFormat::Tga) => Some(Format::Tga),
        Ok(image::ImageFormat::Pnm) => Some(Format::Pnm),
        Ok(image::ImageFormat::Ico) => Some(Format::Ico),
        _ => None,
    }
}

/// decodes signature-detectable bytes into rgba8, enforcing `limits`.
///
/// Use `decode_with_format` when the format is known but has no magic signature.
pub fn decode(bytes: &[u8], limits: Limits) -> Result<Image, Error> {
    let format = detect(bytes).ok_or(Error::UnknownFormat)?;
    decode_with_format(bytes, format, limits)
}

/// decodes bytes using an explicitly supplied format, including formats without magic bytes.
pub fn decode_with_format(bytes: &[u8], format: Format, limits: Limits) -> Result<Image, Error> {
    match format {
        Format::Qoi => decode_qoi(bytes, limits),
        _ => decode_image(bytes, format, limits),
    }
}

fn decode_image(bytes: &[u8], format: Format, limits: Limits) -> Result<Image, Error> {
    let image_format = format.image_format().ok_or(Error::UnsupportedFormat)?;
    let mut dimension_reader = ImageReader::with_format(Cursor::new(bytes), image_format);
    dimension_reader.limits(decoder_limits(limits));
    let (width, height) = dimension_reader
        .into_dimensions()
        .map_err(|e| Error::Decode(e.to_string()))?;
    validate_dimensions(width, height, PixelFormat::Rgba8, limits).map_err(Error::Limit)?;

    let mut reader = ImageReader::with_format(Cursor::new(bytes), image_format);
    reader.limits(decoder_limits(limits));
    let dynamic = reader.decode().map_err(|e| Error::Decode(e.to_string()))?;
    let rgba = dynamic.into_rgba8();
    let (width, height) = rgba.dimensions();
    Image::from_data(width, height, PixelFormat::Rgba8, rgba.into_raw(), limits)
        .map_err(Error::Limit)
}

fn decoder_limits(limits: Limits) -> image::Limits {
    let mut decoder_limits = image::Limits::default();
    decoder_limits.max_image_width = Some(limits.max_dimension);
    decoder_limits.max_image_height = Some(limits.max_dimension);
    decoder_limits.max_alloc = Some(limits.max_pixels.saturating_mul(4));
    decoder_limits
}

fn decode_qoi(bytes: &[u8], limits: Limits) -> Result<Image, Error> {
    let header = qoi::decode_header(bytes).map_err(|e| Error::Decode(e.to_string()))?;
    validate_dimensions(header.width, header.height, PixelFormat::Rgba8, limits)
        .map_err(Error::Limit)?;
    let (_, decoded) = qoi::decode_to_vec(bytes).map_err(|e| Error::Decode(e.to_string()))?;
    Image::from_data(
        header.width,
        header.height,
        PixelFormat::Rgba8,
        decoded,
        limits,
    )
    .map_err(Error::Limit)
}

/// encodes an image in the requested format.
pub fn encode(image: &Image, format: Format) -> Result<Vec<u8>, Error> {
    encode_with_limits(image, format, Limits::default())
}

/// encodes an image while enforcing conversion limits.
pub fn encode_with_limits(image: &Image, format: Format, limits: Limits) -> Result<Vec<u8>, Error> {
    match format {
        Format::Qoi => {
            let rgba = image.try_to_rgba8(limits).map_err(Error::Limit)?;
            qoi::encode_to_vec(rgba.as_bytes(), rgba.width(), rgba.height())
                .map_err(|e| Error::Encode(e.to_string()))
        }
        Format::Ico => Err(Error::UnsupportedFormat),
        Format::Pnm | Format::Jpeg => {
            let rgb = image.try_to_rgb8_on_white(limits).map_err(Error::Limit)?;
            let mut pixels = Vec::new();
            pixels
                .try_reserve_exact(rgb.as_bytes().len())
                .map_err(|_| Error::Limit(pixl_core::Error::AllocationFailed))?;
            pixels.extend_from_slice(rgb.as_bytes());
            let buffer = image::RgbImage::from_raw(rgb.width(), rgb.height(), pixels)
                .ok_or_else(|| Error::Encode("failed to build output buffer".into()))?;
            let mut out = Cursor::new(Vec::new());
            buffer
                .write_to(
                    &mut out,
                    if format == Format::Jpeg {
                        image::ImageFormat::Jpeg
                    } else {
                        image::ImageFormat::Pnm
                    },
                )
                .map_err(|e| Error::Encode(e.to_string()))?;
            Ok(out.into_inner())
        }
        _ => {
            let rgba = image.try_to_rgba8(limits).map_err(Error::Limit)?;
            let mut pixels = Vec::new();
            pixels
                .try_reserve_exact(rgba.as_bytes().len())
                .map_err(|_| Error::Limit(pixl_core::Error::AllocationFailed))?;
            pixels.extend_from_slice(rgba.as_bytes());
            let buffer = image::RgbaImage::from_raw(rgba.width(), rgba.height(), pixels)
                .ok_or_else(|| Error::Encode("failed to build output buffer".into()))?;
            let mut out = Cursor::new(Vec::new());
            buffer
                .write_to(
                    &mut out,
                    format.image_format().ok_or(Error::UnsupportedFormat)?,
                )
                .map_err(|e| Error::Encode(e.to_string()))?;
            Ok(out.into_inner())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_image() -> Image {
        let mut img = Image::new(4, 3, PixelFormat::Rgba8, Limits::default()).unwrap();
        for (i, b) in img.as_bytes_mut().iter_mut().enumerate() {
            *b = (i * 37) as u8;
        }
        img
    }

    #[test]
    fn detects_qoi_magic() {
        assert_eq!(detect(b"qoif\x00\x00\x00\x01"), Some(Format::Qoi));
    }

    #[test]
    fn format_from_extension() {
        assert_eq!(Format::from_ext("PNG"), Some(Format::Png));
        assert_eq!(Format::from_ext("jpeg"), Some(Format::Jpeg));
        assert_eq!(Format::from_ext("qoi"), Some(Format::Qoi));
        assert_eq!(Format::from_ext("tga"), Some(Format::Tga));
        assert_eq!(Format::from_ext("ppm"), Some(Format::Pnm));
        assert_eq!(Format::from_ext("pgm"), None);
        assert_eq!(Format::from_ext("pbm"), None);
        assert_eq!(Format::from_ext("ico"), Some(Format::Ico));
        assert_eq!(Format::from_ext("xyz"), None);
    }

    #[test]
    fn png_round_trip() {
        let img = test_image();
        let bytes = encode(&img, Format::Png).unwrap();
        assert_eq!(detect(&bytes), Some(Format::Png));
        let decoded = decode(&bytes, Limits::default()).unwrap();
        assert_eq!(decoded.as_bytes(), img.as_bytes());
    }

    #[test]
    fn qoi_round_trip() {
        let img = test_image();
        let bytes = encode(&img, Format::Qoi).unwrap();
        assert_eq!(detect(&bytes), Some(Format::Qoi));
        let decoded = decode(&bytes, Limits::default()).unwrap();
        assert_eq!(decoded.as_bytes(), img.as_bytes());
    }

    #[test]
    fn bmp_round_trip() {
        let img = test_image();
        let bytes = encode(&img, Format::Bmp).unwrap();
        let decoded = decode(&bytes, Limits::default()).unwrap();
        assert_eq!(decoded.as_bytes(), img.as_bytes());
    }

    #[test]
    fn jpeg_round_trip_is_lossy() {
        let img = test_image();
        let bytes = encode(&img, Format::Jpeg).unwrap();
        let decoded = decode(&bytes, Limits::default()).unwrap();
        assert_eq!(decoded.width(), 4);
        assert_eq!(decoded.height(), 3);
    }

    #[test]
    fn gif_round_trip() {
        let img = test_image();
        let bytes = encode(&img, Format::Gif).unwrap();
        let decoded = decode(&bytes, Limits::default()).unwrap();
        assert_eq!(decoded.width(), 4);
        assert_eq!(decoded.height(), 3);
    }

    #[test]
    fn webp_round_trip() {
        let img = test_image();
        let bytes = encode(&img, Format::WebP).unwrap();
        let decoded = decode(&bytes, Limits::default()).unwrap();
        assert_eq!(decoded.width(), 4);
        assert_eq!(decoded.height(), 3);
    }

    #[test]
    fn tga_round_trip() {
        let img = test_image();
        let bytes = encode(&img, Format::Tga).unwrap();
        assert_eq!(detect(&bytes), None);
        let decoded = decode_with_format(&bytes, Format::Tga, Limits::default()).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (4, 3));
    }

    #[test]
    fn pnm_round_trip() {
        let img = test_image();
        let bytes = encode(&img, Format::Pnm).unwrap();
        let decoded = decode(&bytes, Limits::default()).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (4, 3));
        assert!(
            decoded
                .as_bytes()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );
    }

    #[test]
    fn ico_is_decode_only() {
        assert_eq!(
            encode(&test_image(), Format::Ico),
            Err(Error::UnsupportedFormat)
        );
    }

    #[test]
    fn rejects_pixel_limit_before_decode() {
        let bytes = encode(&test_image(), Format::Png).unwrap();
        let limits = Limits {
            max_dimension: 10,
            max_pixels: 4,
        };
        assert!(matches!(decode(&bytes, limits), Err(Error::Limit(_))));
    }

    #[test]
    fn rejects_unknown_format() {
        assert_eq!(
            decode(b"not an image", Limits::default()),
            Err(Error::UnknownFormat)
        );
    }

    #[test]
    fn rejects_truncated_file() {
        let bytes = b"\x89PNG\r\n\x1a\n";
        assert!(matches!(
            decode(bytes, Limits::default()),
            Err(Error::Decode(_))
        ));
    }
}
