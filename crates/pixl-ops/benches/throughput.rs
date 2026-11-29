//! reproducible microbenchmarks; run with `cargo bench -p pixl-ops`.
//!
//! prints measured results only. no numbers are hardcoded.

use std::time::Instant;

use pixl_codecs::{Format, decode, encode};
use pixl_core::{Image, Limits, PixelFormat};
use pixl_ops::{Axis, Filter, brightness, composite, gaussian_blur, grayscale, resize};

fn bench<T>(name: &str, iterations: u32, mut f: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..iterations {
        std::hint::black_box(f());
    }
    let elapsed = start.elapsed();
    println!(
        "{name}: {iterations} iterations in {elapsed:?} ({:?}/iter)",
        elapsed / iterations
    );
}

fn main() {
    let width = 1024u32;
    let height = 768u32;
    let limits = Limits::default();
    let mut image = Image::new(width, height, PixelFormat::Rgba8, limits).unwrap();
    for (i, b) in image.as_bytes_mut().iter_mut().enumerate() {
        *b = (i % 251) as u8;
    }

    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            info.lines().find_map(|line| {
                line.strip_prefix("model name")
                    .map(|v| v.trim().trim_start_matches(':').trim().to_string())
            })
        })
        .unwrap_or_else(|| std::env::consts::ARCH.to_string());
    println!("cpu: {cpu} ({})", std::env::consts::ARCH);
    println!("msrv: {}", env!("CARGO_PKG_RUST_VERSION"));
    println!("image: {width}x{height} rgba8");
    println!("threads: {}", rayon::current_num_threads());

    let iterations = 5;

    bench("grayscale", iterations, || {
        grayscale(&image, limits).unwrap()
    });
    bench("brightness", iterations, || {
        brightness(&image, 10, limits).unwrap()
    });
    bench("blur sigma=2", iterations, || {
        gaussian_blur(&image, 2.0, limits).unwrap()
    });
    bench("resize 512x384 lanczos3", iterations, || {
        resize(&image, 512, 384, Filter::Lanczos3, limits).unwrap()
    });
    bench("composite full frame", iterations, || {
        composite(&image, &image, 0, 0, limits).unwrap()
    });
    bench("append horizontal", iterations, || {
        pixl_ops::append(&image, &image, Axis::Horizontal, limits).unwrap()
    });

    let png = encode(&image, Format::Png).unwrap();
    let jpeg = encode(&image, Format::Jpeg).unwrap();
    let webp = encode(&image, Format::WebP).unwrap();
    let qoi = encode(&image, Format::Qoi).unwrap();
    bench("png decode", iterations, || decode(&png, limits).unwrap());
    bench("jpeg decode", iterations, || decode(&jpeg, limits).unwrap());
    bench("webp decode", iterations, || decode(&webp, limits).unwrap());
    bench("qoi decode", iterations, || decode(&qoi, limits).unwrap());
    bench("png encode", iterations, || {
        encode(&image, Format::Png).unwrap()
    });
    bench("jpeg encode", iterations, || {
        encode(&image, Format::Jpeg).unwrap()
    });
    bench("webp encode", iterations, || {
        encode(&image, Format::WebP).unwrap()
    });
    bench("qoi encode", iterations, || {
        encode(&image, Format::Qoi).unwrap()
    });
}
