//! pixl command-line interface.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

use pixl_codecs::{Format, decode_with_format, detect, encode};
use pixl_core::{Image, Limits};
use pixl_ops as ops;

const HELP: &str = "\
pixl - native rust image processing

usage:
  pixl <input> [operations] <output>
  pixl identify <input> [input...]
  pixl compare <a> <b>

operations:
  -resize wxh          resize (0 for one dimension preserves aspect)
  -crop wxh+x+y        crop a region
  -rotate n            rotate clockwise by 90/180/270 degrees
  -flip h|v            flip horizontally or vertically
  -blur 0xsigma        gaussian blur
  -sharpen sigmaxamount sharpen with an unsharp mask
  -grayscale           convert to grayscale, preserving alpha
  -brightness n        add n to each colour channel (-255..255)
  -contrast n          adjust contrast (-255..255)
  -gamma n             gamma correction in hundredths (100 = 1.0)
  -composite file+x+y  composite file at an offset
  -append file+axis    append file horizontally or vertically
  -gradient wxh+c1+c2  generate a horizontal gradient (hex rgba)

formats: png, jpeg, webp, bmp, gif, qoi, tga, pnm; ico decode-only
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("pixl: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print!("{HELP}");
        return Ok(());
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!("pixl {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    match args[0].as_str() {
        "identify" => identify(&args[1..]),
        "compare" => compare(&args[1..]),
        _ => process(args),
    }
}

fn format_for_path(path: &str, bytes: &[u8]) -> Option<Format> {
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(Format::from_ext);
    if extension == Some(Format::Tga) {
        extension
    } else {
        detect(bytes)
    }
}

fn read_image(path: &str, limits: Limits) -> Result<(Image, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let format = format_for_path(path, &bytes)
        .ok_or_else(|| format!("{path}: cannot detect image format"))?;
    let image = decode_with_format(&bytes, format, limits).map_err(|e| format!("{path}: {e}"))?;
    Ok((image, bytes))
}

fn identify(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("identify needs at least one input".into());
    }
    let limits = Limits::default();
    for path in args {
        let (image, bytes) = read_image(path, limits)?;
        let format = format_for_path(path, &bytes)
            .map(Format::ext)
            .unwrap_or("unknown");
        println!(
            "{}: {}x{} {} {} bytes",
            path,
            image.width(),
            image.height(),
            format,
            image.as_bytes().len()
        );
    }
    Ok(())
}

fn compare(args: &[String]) -> Result<(), String> {
    if args.len() != 2 {
        return Err("compare needs exactly two inputs".into());
    }
    let limits = Limits::default();
    let (a, _) = read_image(&args[0], limits)?;
    let (b, _) = read_image(&args[1], limits)?;
    if (a.width(), a.height()) != (b.width(), b.height()) {
        return Err(format!(
            "cannot compare images with different dimensions: {}x{} vs {}x{}",
            a.width(),
            a.height(),
            b.width(),
            b.height()
        ));
    }
    let mut different = 0u64;
    let mut max_delta = 0u8;
    for (x, y) in a.as_bytes().iter().zip(b.as_bytes()) {
        let delta = x.abs_diff(*y);
        if delta != 0 {
            different += 1;
            max_delta = max_delta.max(delta);
        }
    }
    println!("differing bytes: {different}");
    println!("max channel delta: {max_delta}");
    Ok(())
}

fn process(args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: pixl <input> [operations] <output>".into());
    }
    let input = &args[0];
    let output = &args[args.len() - 1];
    let limits = Limits::default();
    let (mut image, _) = read_image(input, limits)?;
    let mut i = 1;
    while i < args.len() - 1 {
        let flag = &args[i];
        let takes_value = flag != "-grayscale";
        let rest = if takes_value {
            let value = args
                .get(i + 1)
                .ok_or_else(|| format!("{flag} needs a value"))?;
            std::slice::from_ref(value)
        } else {
            &[][..]
        };
        image = apply_operation(image, flag, rest, limits)?;
        i += if takes_value { 2 } else { 1 };
    }
    let format = Format::from_ext(
        Path::new(output)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or(""),
    )
    .ok_or_else(|| format!("unknown output format for {output}"))?;
    let bytes = encode(&image, format).map_err(|e| e.to_string())?;
    atomic_write(Path::new(output), &bytes).map_err(|e| format!("{output}: {e}"))
}

fn atomic_write(output: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if output.file_name().is_none() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "output path has no file name",
        ));
    }
    let mut temp_path = None;
    let mut file = None;
    for _ in 0..32 {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".pixl-{}-{id}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(created) => {
                temp_path = Some(candidate);
                file = Some(created);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    let temp_path = temp_path.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "could not reserve a temporary output file",
        )
    })?;
    let mut file =
        file.ok_or_else(|| std::io::Error::other("temporary output file handle was not created"))?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        #[cfg(windows)]
        if output.exists() {
            std::fs::remove_file(output)?;
        }
        std::fs::rename(&temp_path, output)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    result
}

fn apply_operation(
    image: Image,
    flag: &str,
    rest: &[String],
    limits: Limits,
) -> Result<Image, String> {
    let value = rest.first().map(String::as_str).unwrap_or("");
    match flag {
        "-resize" => {
            let (w, h) = parse_dimensions(value)?;
            ops::resize(&image, w, h, ops::Filter::Lanczos3, limits).map_err(|e| e.to_string())
        }
        "-crop" => {
            let (w, h, x, y) = parse_crop(value)?;
            ops::crop(&image, x, y, w, h, limits).map_err(|e| e.to_string())
        }
        "-rotate" => {
            let deg = value
                .parse::<i32>()
                .map_err(|_| format!("invalid rotation: {value}"))?;
            let rotation = ops::Rotation::from_degrees(deg)
                .ok_or_else(|| format!("rotation must be 90/180/270, got {deg}"))?;
            ops::rotate(&image, rotation, limits).map_err(|e| e.to_string())
        }
        "-flip" => {
            let direction = match value {
                "h" | "horizontal" => ops::Direction::Horizontal,
                "v" | "vertical" => ops::Direction::Vertical,
                _ => return Err(format!("flip must be h or v, got {value}")),
            };
            ops::flip(&image, direction, limits).map_err(|e| e.to_string())
        }
        "-grayscale" => ops::grayscale(&image, limits).map_err(|e| e.to_string()),
        "-brightness" => {
            let amount = value
                .parse::<i16>()
                .map_err(|_| "invalid brightness".to_string())?;
            ops::brightness(&image, amount, limits).map_err(|e| e.to_string())
        }
        "-contrast" => {
            let factor = value
                .parse::<i16>()
                .map_err(|_| "invalid contrast".to_string())?;
            ops::contrast(&image, factor, limits).map_err(|e| e.to_string())
        }
        "-gamma" => {
            let gamma = value
                .parse::<u32>()
                .map_err(|_| "invalid gamma".to_string())?;
            ops::gamma(&image, gamma, limits).map_err(|e| e.to_string())
        }
        "-blur" => {
            let sigma = parse_blur(value)?;
            ops::gaussian_blur(&image, sigma, limits).map_err(|e| e.to_string())
        }
        "-sharpen" => {
            let (sigma, amount) = parse_sharpen(value)?;
            ops::sharpen(&image, sigma, amount, limits).map_err(|e| e.to_string())
        }
        "-composite" => {
            let (path, x, y) = parse_composite(value)?;
            let (overlay, _) = read_image(&path, limits)?;
            ops::composite(&image, &overlay, x, y, limits).map_err(|e| e.to_string())
        }
        "-append" => {
            let (path, axis) = parse_append(value)?;
            let (other, _) = read_image(&path, limits)?;
            let axis = match axis {
                "h" | "horizontal" => ops::Axis::Horizontal,
                "v" | "vertical" => ops::Axis::Vertical,
                _ => return Err(format!("append axis must be h or v, got {axis}")),
            };
            ops::append(&image, &other, axis, limits).map_err(|e| e.to_string())
        }
        "-gradient" => {
            let (w, h, start, end) = parse_gradient(value)?;
            ops::gradient(w, h, start, end, limits).map_err(|e| e.to_string())
        }
        _ => Err(format!("unknown operation: {flag}")),
    }
}

fn parse_dimensions(value: &str) -> Result<(u32, u32), String> {
    let (w, h) = value.split_once('x').ok_or("resize expects wxh")?;
    Ok((
        w.parse().map_err(|_| "invalid width")?,
        h.parse().map_err(|_| "invalid height")?,
    ))
}

fn parse_crop(value: &str) -> Result<(u32, u32, u32, u32), String> {
    let (dim, offset) = value.split_once('+').ok_or("crop expects wxh+x+y")?;
    let (w, h) = parse_dimensions(dim)?;
    let (x, y) = offset.split_once('+').ok_or("crop expects wxh+x+y")?;
    Ok((
        w,
        h,
        x.parse().map_err(|_| "invalid x")?,
        y.parse().map_err(|_| "invalid y")?,
    ))
}

fn parse_blur(value: &str) -> Result<f64, String> {
    let sigma = value
        .strip_prefix("0x")
        .unwrap_or(value)
        .parse::<f64>()
        .map_err(|_| "invalid blur")?;
    if sigma <= 0.0 {
        return Err("blur sigma must be positive".into());
    }
    Ok(sigma)
}

fn parse_sharpen(value: &str) -> Result<(f64, f64), String> {
    let (sigma, amount) = value
        .split_once('x')
        .ok_or("sharpen expects sigmaxamount")?;
    Ok((
        sigma.parse().map_err(|_| "invalid sigma")?,
        amount.parse().map_err(|_| "invalid amount")?,
    ))
}

fn parse_composite(value: &str) -> Result<(String, i64, i64), String> {
    let (path, offset) = value.rsplit_once('+').ok_or("composite expects file+x+y")?;
    let (path, x) = path.rsplit_once('+').ok_or("composite expects file+x+y")?;
    Ok((
        path.to_string(),
        x.parse().map_err(|_| "invalid x")?,
        offset.parse().map_err(|_| "invalid y")?,
    ))
}

fn parse_append(value: &str) -> Result<(String, &str), String> {
    let (path, axis) = value.rsplit_once('+').ok_or("append expects file+axis")?;
    Ok((path.to_string(), axis))
}

fn parse_gradient(value: &str) -> Result<(u32, u32, [u8; 4], [u8; 4]), String> {
    let parts: Vec<&str> = value.split('+').collect();
    if parts.len() != 3 {
        return Err("gradient expects wxh+color+color".into());
    }
    let (w, h) = parse_dimensions(parts[0])?;
    Ok((w, h, parse_color(parts[1])?, parse_color(parts[2])?))
}

fn parse_color(value: &str) -> Result<[u8; 4], String> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 8 {
        return Err(format!(
            "colour must be 8 hex digits (rrggbbaa), got {value}"
        ));
    }
    let mut out = [0u8; 4];
    for (i, chunk) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let text = std::str::from_utf8(chunk).map_err(|_| "invalid colour")?;
        out[i] = u8::from_str_radix(text, 16).map_err(|_| "invalid colour")?;
    }
    Ok(out)
}
