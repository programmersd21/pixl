# dependencies

this page explains what pixl depends on and why. it was last reviewed on 2026-11-28 against crates.io metadata and the cargo 1.100 documentation.

## direct dependencies

| crate | version | msrv | license | why it is here |
|:--|:--|:--|:--|:--|
| `image` | 0.25.10 | 1.88 | mit or apache-2.0 | handles png, jpeg, gif, webp and bmp through one interface |
| `qoi` | 0.4.1 | 1.61 | mit or apache-2.0 | qoi is not supported by `image` |
| `fast_image_resize` | 6.2.0 | 1.87 | mit or apache-2.0 | resize with runtime simd and a portable fallback |
| `rayon` | 1.12.0 | 1.80 | mit or apache-2.0 | bounded parallelism for independent pixel loops |

all four are pinned exactly in `Cargo.toml` and recorded in `Cargo.lock`, so a build is reproducible.

## why the msrv is 1.88

the oldest requirement comes from `image` 0.25.10, which needs rust 1.88. the workspace uses edition 2024 and resolver 3. rust 1.100 is used for development, but the code should still build on 1.88.

## publish-age cooldown

`.cargo/config.toml` sets a three-day minimum publish age. that means a brand new release of a dependency is not picked up immediately during resolution. it gives maintainers and downstream users time to notice problems before pixl depends on a release that is only hours old.

## what was deliberately left out

- **clap.** a small manual parser covers the fixed command grammar without a derive macro.
- **thiserror.** the three error types are short enough to implement `Display` directly.
- **a separate colour crate.** conversion is a few functions in core and ops.
- **a separate cache crate.** scratch buffers stay local to the operation that uses them.
- **duplicate codecs.** `image` already provides the decoders and encoders for five formats.

## licensing

all direct dependencies are dual-licensed under mit and apache-2.0, which matches pixl's own dual licence. pixl itself ships both `LICENSE-MIT` and `LICENSE-APACHE`.
