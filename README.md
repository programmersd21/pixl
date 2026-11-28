<div align="center">

# pixl

native rust image processing, right in your terminal.

<p align="center">
  <img src="https://img.shields.io/badge/rust-2024-cba6f7?style=for-the-badge&logo=rust&logoColor=white&labelColor=313244" alt="rust 2024">
  <a href="https://github.com/programmersd21/pixl/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/programmersd21/pixl/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&labelColor=313244&color=fab387&label=ci" alt="ci status"></a>
  <img src="https://img.shields.io/badge/msrv-1.88-a6e3a1?style=for-the-badge&logo=rust&logoColor=white&labelColor=313244" alt="msrv 1.88">
  <img src="https://img.shields.io/badge/simd-runtime-89b4fa?style=for-the-badge&logo=rust&logoColor=white&labelColor=313244" alt="runtime simd">
  <a href="#license"><img src="https://img.shields.io/badge/license-mit%2Fapache-f5e0dc?style=for-the-badge&logo=opensourceinitiative&logoColor=white&labelColor=313244" alt="mit or apache 2.0"></a>
  <a href="https://github.com/sponsors/programmersd21"><img src="https://img.shields.io/badge/sponsor-support_pixl-ea4aaa?style=for-the-badge&logo=githubsponsors&logoColor=white&labelColor=313244" alt="sponsor pixl"></a>
</p>

<table>
  <tr>
    <td align="center"><img src="assets/original.png" alt="original colour castle photo" width="420"><br><sub>original</sub></td>
    <td align="center"><img src="assets/grayscale.png" alt="same castle photo after pixl grayscale" width="420"><br><sub>after <code>-grayscale</code></sub></td>
  </tr>
</table>

<p align="center">
  <a href="#usage">usage</a> |
  <a href="#features">features</a> |
  <a href="#design">design</a> |
  <a href="#development">development</a> |
  <a href="#preview">preview</a>
</p>

pixl takes a file, applies a chain of operations, and writes a new file. no daemon, no config file, no network calls, no telemetry.

```console
$ pixl in.png -resize 320x180 small.png
$ pixl identify in.png small.png
in.png: 1920x1080 png 8294400 bytes
small.png: 320x180 png 230400 bytes
$ pixl compare in.png in.png
differing bytes: 0
max channel delta: 0
```

## features

- **checked memory.** images are rgba8 buffers, with dimension and pixel limits enforced before allocation. bad input returns an error, not a huge allocation.
- **fast resize.** `fast_image_resize` picks simd at runtime and falls back to scalar code. no `target-cpu=native` needed.
- **few dependencies.** four pinned crates, no cli framework, no proc macros, no duplicate codecs.
- **predictable behaviour.** jpeg alpha is composited onto white, gif stores one frame, and the docs only list what has been tested.
- **no unsafe.** no `unsafe` blocks, and one global rayon pool for row work.

> [!note]
> pixl is not an imagemagick clone. there is no processing graph, no plugin system, and no animated gif or icc profile support yet. use imagemagick if you need those.

## install

requires rust 1.88 or newer.

```sh
cargo build --release -p pixl-cli
./target/release/pixl --version
```

<details>
<summary>why rust 1.88?</summary>

the `image` crate sets the floor at 1.88. the workspace uses edition 2024 and resolver 3. see [docs/dependencies.md](docs/dependencies.md) for the full dependency list.

</details>

## usage

```sh
# resize and convert to webp
pixl input.png -resize 1920x1080 output.webp

# blur
pixl input.png -blur 0x8 output.png

# chain operations, applied in order
pixl input.png -grayscale -flip h output.qoi

# inspect and compare
pixl identify input.png
pixl compare original.png modified.png
```

run `pixl --help` for every operation.

### commands

| command | description |
|:--|:--|
| `pixl <input> [ops] <output>` | apply operations in order and write the output |
| `pixl identify <input>...` | show dimensions, format and byte count |
| `pixl compare <first> <second>` | show differing bytes and the largest channel delta |
| `pixl --help` | list all operations |
| `pixl --version` | print the version |

### operations

| operation | value | example |
|:--|:--|:--|
| `-resize` | `wxh`, use `0` to keep aspect | `-resize 800x0` |
| `-crop` | `wxh+x+y` | `-crop 800x600+0+0` |
| `-rotate` | `90`, `180` or `270` | `-rotate 90` |
| `-flip` | `h` or `v` | `-flip v` |
| `-blur` | `0xsigma` | `-blur 0x8` |
| `-sharpen` | `sigmaxamount` | `-sharpen 1x2` |
| `-grayscale` | none | `-grayscale` |
| `-brightness` | `-255` to `255` | `-brightness 20` |
| `-contrast` | `-255` to `255` | `-contrast 30` |
| `-gamma` | hundredths, `100` is 1.0 | `-gamma 220` |
| `-composite` | `file+x+y` | `-composite overlay.png+10+10` |
| `-append` | `file+h` or `file+v` | `-append other.png+h` |
| `-gradient` | `wxh+color+color` | `-gradient 800x400+#ff0000ff+#0000ffff` |

colours are eight hex digits: `rrggbbaa`.

### formats

| format | decode | encode | note |
|:--|:--:|:--:|:--|
| png | yes | yes | rgba8 round trip tested |
| jpeg | yes | yes | alpha composited onto white |
| webp | yes | yes | through `image` |
| bmp | yes | yes | rgba8 round trip tested |
| gif | yes | yes | first frame only, static output |
| qoi | yes | yes | through `qoi` |

## design

```mermaid
flowchart LR
    a[input file] --> b[detect + decode]
    b --> c[rgba8 image]
    c --> d[ordered operations]
    d --> e[encode]
    e --> f[output file]
```

decoding always produces rgba8, so operations never branch on the source format. dimensions and allocation are checked before a buffer exists. resize uses precomputed coefficients with runtime cpu detection, and blur is a separable convolution.

| crate | role |
|:--|:--|
| `crates/pixl-core` | image representation, pixel formats and limits |
| `crates/pixl-codecs` | format detection, decode and encode |
| `crates/pixl-ops` | operations and bounded parallelism |
| `crates/pixl-cli` | parsing, ordered operations and diagnostics |

<details>
<summary>why no color or cache crate?</summary>

colour conversion is a few functions in core and ops, and scratch buffers stay local to the operation that uses them. separate crates would add layers without solving a problem.

</details>

## development

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps
cargo bench -p pixl-ops
```

benchmarks print numbers measured on the machine that ran them. read [contributing.md](CONTRIBUTING.md) before opening a pull request.

## ai disclosure

llms helped write this project. everything was reviewed and tested by a human. see [ai_policy.md](AI_POLICY.md).

## license

licensed under either of [mit](LICENSE-MIT) or [apache 2.0](LICENSE-APACHE), at your option.

## preview

every image below was produced from `assets/original.png` with the pixl binary. each caption shows the exact flag used.

<table>
  <tr>
    <td align="center"><img src="assets/original.png" alt="source castle photo" width="220"><br><sub>source</sub></td>
    <td align="center"><img src="assets/effects/resize.png" alt="castle resized to 256 by 256" width="220"><br><sub><code>-resize 256x256</code></sub></td>
    <td align="center"><img src="assets/effects/crop.png" alt="castle cropped to a 256 by 256 region" width="220"><br><sub><code>-crop 256x256+128+128</code></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/effects/rotate.png" alt="castle rotated 90 degrees" width="220"><br><sub><code>-rotate 90</code></sub></td>
    <td align="center"><img src="assets/effects/flip.png" alt="castle flipped horizontally" width="220"><br><sub><code>-flip h</code></sub></td>
    <td align="center"><img src="assets/effects/grayscale.png" alt="castle converted to grayscale" width="220"><br><sub><code>-grayscale</code></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/effects/brightness.png" alt="castle with increased brightness" width="220"><br><sub><code>-brightness 40</code></sub></td>
    <td align="center"><img src="assets/effects/contrast.png" alt="castle with increased contrast" width="220"><br><sub><code>-contrast 60</code></sub></td>
    <td align="center"><img src="assets/effects/gamma.png" alt="castle with gamma correction" width="220"><br><sub><code>-gamma 150</code></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/effects/blur.png" alt="castle with gaussian blur" width="220"><br><sub><code>-blur 0x3</code></sub></td>
    <td align="center"><img src="assets/effects/sharpen.png" alt="castle sharpened with an unsharp mask" width="220"><br><sub><code>-sharpen 1x3</code></sub></td>
    <td align="center"><img src="assets/effects/gradient.png" alt="horizontal colour gradient" width="220"><br><sub><code>-gradient</code></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/effects/composite.png" alt="gradient composited over the castle" width="220"><br><sub><code>-composite</code></sub></td>
    <td align="center"><img src="assets/effects/append.png" alt="castle and gradient appended side by side" width="220"><br><sub><code>-append</code></sub></td>
    <td align="center"><img src="assets/effects/photo.jpeg" alt="castle encoded as jpeg" width="220"><br><sub><code>.jpg</code> output</sub></td>
  </tr>
</table>

---

<p align="center">
  built for people who like small, correct tools.
  <br>
  <a href="https://github.com/programmersd21/pixl">source code</a> |
  <a href="https://github.com/programmersd21/pixl/issues">report an issue</a> |
  <a href="AI_POLICY.md">ai policy</a>
</p>

</div>
