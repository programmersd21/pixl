# changelog

all notable changes to this project are documented in this file.

the format is based on [keep a changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [semantic versioning](https://semver.org/spec/v2.0.0.html).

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
- gaussian blur rejects sigma values above 1000 to bound kernel allocation.

[0.1.0]: https://github.com/programmersd21/pixl/releases/tag/v0.1.0
