//! reference tests with hand-computed expected outputs.

use pixl_core::{Image, Limits, PixelFormat};
use pixl_ops::{
    Axis, Direction, Filter, Rotation, append, brightness, contrast, crop, flip, gamma, gradient,
    grayscale, resize, rotate,
};

fn limits() -> Limits {
    Limits::default()
}

fn solid(w: u32, h: u32, px: [u8; 4]) -> Image {
    let mut img = Image::new(w, h, PixelFormat::Rgba8, limits()).unwrap();
    for chunk in img.as_bytes_mut().as_chunks_mut::<4>().0.iter_mut() {
        chunk.copy_from_slice(&px);
    }
    img
}

#[test]
fn grayscale_uses_rec601_luma() {
    let img = solid(1, 1, [255, 0, 0, 200]);
    let out = grayscale(&img, limits()).unwrap();
    let expected = ((54u16 * 255 + 128) / 256) as u8;
    assert_eq!(
        out.pixel(0, 0).unwrap(),
        &[expected, expected, expected, 200]
    );
}

#[test]
fn brightness_matches_addition() {
    let img = solid(1, 1, [100, 200, 250, 77]);
    let out = brightness(&img, 30, limits()).unwrap();
    assert_eq!(out.pixel(0, 0).unwrap(), &[130, 230, 255, 77]);
}

#[test]
fn gamma_two_squares_midtone() {
    let img = solid(1, 1, [128, 128, 128, 255]);
    let out = gamma(&img, 200, limits()).unwrap();
    let expected = ((128.0f64 / 255.0).powf(0.5) * 255.0).round() as u8;
    assert_eq!(out.pixel(0, 0).unwrap()[0], expected);
}

#[test]
fn contrast_identity_at_zero() {
    let img = solid(1, 1, [64, 128, 200, 255]);
    let out = contrast(&img, 0, limits()).unwrap();
    assert_eq!(out.pixel(0, 0), img.pixel(0, 0));
}

#[test]
fn rotate_270_moves_pixels() {
    let mut img = solid(2, 1, [0, 0, 0, 255]);
    img.as_bytes_mut()[..4].copy_from_slice(&[1, 2, 3, 255]);
    img.as_bytes_mut()[4..8].copy_from_slice(&[4, 5, 6, 255]);
    let out = rotate(&img, Rotation::D270, limits()).unwrap();
    assert_eq!((out.width(), out.height()), (1, 2));
    assert_eq!(out.pixel(0, 0).unwrap(), &[1, 2, 3, 255]);
    assert_eq!(out.pixel(0, 1).unwrap(), &[4, 5, 6, 255]);
}

#[test]
fn flip_vertical_reverses_rows() {
    let mut img = solid(1, 2, [0, 0, 0, 255]);
    img.as_bytes_mut()[..4].copy_from_slice(&[1, 1, 1, 255]);
    img.as_bytes_mut()[4..8].copy_from_slice(&[2, 2, 2, 255]);
    let out = flip(&img, Direction::Vertical, limits()).unwrap();
    assert_eq!(out.pixel(0, 0).unwrap(), &[2, 2, 2, 255]);
    assert_eq!(out.pixel(0, 1).unwrap(), &[1, 1, 1, 255]);
}

#[test]
fn crop_uses_exact_offset() {
    let mut img = solid(3, 3, [0, 0, 0, 255]);
    let offset = 4 * 5;
    img.as_bytes_mut()[offset..offset + 4].copy_from_slice(&[9, 9, 9, 255]);
    let out = crop(&img, 2, 1, 1, 1, limits()).unwrap();
    assert_eq!(out.pixel(0, 0).unwrap(), &[9, 9, 9, 255]);
}

#[test]
fn nearest_resize_replicates_pixels() {
    let img = solid(1, 1, [42, 84, 126, 255]);
    let out = resize(&img, 3, 2, Filter::Nearest, limits()).unwrap();
    assert_eq!((out.width(), out.height()), (3, 2));
    assert!(
        out.as_bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|c| *c == [42, 84, 126, 255])
    );
}

#[test]
fn gradient_midpoint_is_average() {
    let out = gradient(5, 1, [0, 0, 0, 255], [100, 100, 100, 255], limits()).unwrap();
    assert_eq!(out.pixel(2, 0).unwrap(), &[50, 50, 50, 255]);
}

#[test]
fn append_vertical_keeps_source_width() {
    let a = solid(2, 1, [1, 1, 1, 255]);
    let b = solid(1, 1, [2, 2, 2, 255]);
    let out = append(&a, &b, Axis::Vertical, limits()).unwrap();
    assert_eq!((out.width(), out.height()), (2, 2));
    assert_eq!(out.pixel(0, 1).unwrap(), &[2, 2, 2, 255]);
    assert_eq!(out.pixel(1, 1).unwrap(), &[0, 0, 0, 0]);
}
