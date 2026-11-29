//! end-to-end CLI tests using real encoded files.

use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use pixl_codecs::{Format, decode, encode};
use pixl_core::{Image, Limits, PixelFormat};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn temp_dir() -> std::path::PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("pixl-test-{}-{}", std::process::id(), n));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn pixl() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pixl"))
}

fn write_input(path: &std::path::Path, image: &Image) {
    fs::write(path, encode(image, Format::Png).unwrap()).unwrap();
}

fn solid(width: u32, height: u32, px: [u8; 4]) -> Image {
    let mut img = Image::new(width, height, PixelFormat::Rgba8, Limits::default()).unwrap();
    for chunk in img.as_bytes_mut().as_chunks_mut::<4>().0.iter_mut() {
        chunk.copy_from_slice(&px);
    }
    img
}

#[test]
fn help_exits_successfully() {
    let out = pixl().arg("--help").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("usage:"));
}

#[test]
fn identify_reports_dimensions() {
    let dir = temp_dir();
    let input = dir.join("in.png");
    write_input(&input, &solid(5, 3, [1, 2, 3, 255]));
    let out = pixl().arg("identify").arg(&input).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("5x3"), "{text}");
}

#[test]
fn resize_via_cli() {
    let dir = temp_dir();
    let input = dir.join("in.png");
    let output = dir.join("out.png");
    write_input(&input, &solid(4, 4, [255, 0, 0, 255]));
    let out = pixl()
        .arg(&input)
        .arg("-resize")
        .arg("2x2")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = fs::read(&output).unwrap();
    let decoded = decode(&bytes, Limits::default()).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (2, 2));
}

#[test]
fn ordered_operations_are_applied() {
    let dir = temp_dir();
    let input = dir.join("in.png");
    let output = dir.join("out.png");
    write_input(&input, &solid(4, 4, [200, 100, 50, 255]));
    let out = pixl()
        .arg(&input)
        .arg("-grayscale")
        .arg("-flip")
        .arg("h")
        .arg("-brightness")
        .arg("10")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let decoded = decode(&fs::read(&output).unwrap(), Limits::default()).unwrap();
    let px = decoded.pixel(0, 0).unwrap();
    assert_eq!(px[0], px[1]);
    assert_eq!(px[1], px[2]);
    assert_eq!(px[3], 255);
}

#[test]
fn compare_reports_identical_files() {
    let dir = temp_dir();
    let a = dir.join("a.png");
    let b = dir.join("b.png");
    let image = solid(2, 2, [10, 20, 30, 255]);
    write_input(&a, &image);
    write_input(&b, &image);
    let out = pixl().arg("compare").arg(&a).arg(&b).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("differing bytes: 0"), "{text}");
}

#[test]
fn malformed_input_fails_cleanly() {
    let dir = temp_dir();
    let input = dir.join("bad.png");
    fs::write(&input, b"not an image").unwrap();
    let out = pixl().arg("identify").arg(&input).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot detect image format"));
}

#[test]
fn unknown_operation_fails_cleanly() {
    let dir = temp_dir();
    let input = dir.join("in.png");
    let output = dir.join("out.png");
    write_input(&input, &solid(1, 1, [0, 0, 0, 255]));
    let out = pixl()
        .arg(&input)
        .arg("-bogus")
        .arg("1")
        .arg(&output)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown operation"));
}
#[test]
fn identify_decodes_tga_from_extension() {
    let dir = temp_dir();
    let input = dir.join("in.tga");
    let image = solid(3, 2, [10, 20, 30, 255]);
    fs::write(&input, encode(&image, Format::Tga).unwrap()).unwrap();
    let out = pixl().arg("identify").arg(&input).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("3x2 tga"), "{text}");
}

#[test]
fn output_replaces_existing_file() {
    let dir = temp_dir();
    let input = dir.join("in.png");
    let output = dir.join("out.png");
    write_input(&input, &solid(1, 1, [200, 100, 50, 255]));
    write_input(&output, &solid(1, 1, [0, 0, 0, 255]));
    let out = pixl()
        .arg(&input)
        .arg("-grayscale")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let decoded = decode(&fs::read(&output).unwrap(), Limits::default()).unwrap();
    let pixel = decoded.pixel(0, 0).unwrap();
    assert_eq!(pixel[0], pixel[1]);
    assert_eq!(pixel[1], pixel[2]);
}

#[test]
fn input_can_also_be_the_output_path() {
    let dir = temp_dir();
    let path = dir.join("same.png");
    write_input(&path, &solid(1, 1, [200, 100, 50, 255]));
    let out = pixl()
        .arg(&path)
        .arg("-grayscale")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let decoded = decode(&fs::read(&path).unwrap(), Limits::default()).unwrap();
    let pixel = decoded.pixel(0, 0).unwrap();
    assert_eq!(pixel[0], pixel[1]);
    assert_eq!(pixel[1], pixel[2]);
}

#[test]
fn compare_rejects_different_dimensions() {
    let dir = temp_dir();
    let a = dir.join("a.png");
    let b = dir.join("b.png");
    write_input(&a, &solid(1, 1, [0, 0, 0, 255]));
    write_input(&b, &solid(2, 1, [0, 0, 0, 255]));
    let out = pixl().arg("compare").arg(&a).arg(&b).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("different dimensions"));
}
