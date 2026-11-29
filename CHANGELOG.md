# changelog

all notable changes to this project are documented in this file.

the format is based on [keep a changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [semantic versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-11-29

### added

- tga and pnm decoding and encoding, with the `ppm` extension alias.
- ico decoding through the image codec backend.
- decoder dimension and allocation limits configured before generic image decoding.
- workspace package version set to 0.2.0.

### changed

- gaussian blur validates the source against caller limits before allocating scratch memory and filters premultiplied alpha.
- resize filters premultiplied alpha without applying the resizer's built-in alpha pass twice.
- gaussian blur sigma is constrained to a practical finite range of 0.01 through 100.
- append dimensions use checked addition and return an error on overflow.
- composite offsets use checked signed addition instead of overflowing.
- compare exits with an error when image dimensions differ.

### notes

- ico is decode-only; pixl does not encode ico files.
- workspace formatting, strict clippy, all tests, and all-features build pass. decoder limits are backend-enforced, not a complete sandbox. malformed-input fuzzing and release validation remain before a stable release.

## [0.1.0] - 2026-11-28

### added

- workspace with `pixl-core`, `pixl-codecs`, `pixl-ops` and `pixl-cli`.
- contiguous rgba8 image representation with checked dimensions, pixel limits and a zero-dimension guard.
- decode and encode for png, jpeg, webp, bmp, gif and qoi.
- operations: resize, crop, rotate, flip, gaussian blur, sharpen, grayscale,
  brightness, contrast, gamma, composite, append and gradient.
- ordered cli operations, plus `identify` and `compare` commands.
- unit tests, hand-computed reference tests and cli integration tests.
- reproducible benchmarks covering operations and codecs.

### changed

- validation runs before allocation so oversized inputs cannot trigger large allocations.
- gaussian blur accepts finite sigma values from 0.01 through 100 to bound kernel allocation.

[0.1.0]: https://github.com/programmersd21/pixl/releases/tag/v0.1.0
