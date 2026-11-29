<h1 align="center">pixl</h1>

<p align="center">
  <strong>native rust image processing, right in your terminal.</strong>
  <br>
  local processing · rgba8 · bounded decode · nine formats
</p>

<table>
  <tr>
    <td align="center"><img src="assets/original.png" alt="original colour castle photo" width="420"><br><sub>original</sub></td>
    <td align="center"><img src="assets/grayscale.png" alt="same castle photo after pixl grayscale" width="420"><br><sub>after <code>-grayscale</code></sub></td>
  </tr>
</table>

<p align="center">
  <img src="https://img.shields.io/badge/rust-2024-cba6f7?style=for-the-badge&logo=rust&logoColor=white&labelColor=313244" alt="rust 2024">
  <a href="https://github.com/programmersd21/pixl/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/programmersd21/pixl/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&labelColor=313244&color=fab387&label=ci" alt="ci status"></a>
  <img src="https://img.shields.io/badge/msrv-1.88-a6e3a1?style=for-the-badge&logo=rust&logoColor=white&labelColor=313244" alt="msrv 1.88">
  <img src="https://img.shields.io/badge/simd-runtime-89b4fa?style=for-the-badge&logo=rust&logoColor=white&labelColor=313244" alt="runtime simd">
  <a href="https://aur.archlinux.org/packages/pixl-bin"><img src="https://img.shields.io/aur/version/pixl-bin?style=for-the-badge&logo=archlinux&logoColor=white&labelColor=313244&color=cba6f7&label=aur" alt="aur version"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-mit%2Fapache-f5e0dc?style=for-the-badge&logo=opensourceinitiative&logoColor=white&labelColor=313244" alt="mit or apache 2.0"></a>
  <a href="https://github.com/sponsors/programmersd21"><img src="https://img.shields.io/badge/sponsor-support_pixl-ea4aaa?style=for-the-badge&logo=githubsponsors&logoColor=white&labelColor=313244" alt="sponsor pixl"></a>
</p>

<p align="center">
  <a href="#install">install</a> ·
  <a href="#features">features</a> ·
  <a href="#commands">commands</a> ·
  <a href="#design">design</a> ·
  <a href="#preview">preview</a> ·
  <a href="#development">development</a> ·
  <a href="#license">license</a>
</p>

<p align="center">
  <a href="https://github.com/programmersd21/pixl">source code</a> ·
  <a href="https://github.com/programmersd21/pixl/issues">report an issue</a> ·
  <a href="https://github.com/programmersd21/pixl/releases/latest">releases</a>
</p>

---

pixl turns images into whatever you need without sending them anywhere. give it a file, chain operations in order, and write the result in any supported format. it runs locally, uses one rgba8 buffer internally, and checks every dimension before allocating memory.

no account. no network. no telemetry. no daemon.

## why pixl

- **private by design.** everything runs on your machine. no cloud, no hosted service.
- **no GPU requirement.** portable cpu builds with runtime simd detection.
- **built for terminal use.** a small binary, ordered operations, predictable output.
- **useful output.** nine formats, alpha-aware compositing, gradients and filters.
- **scriptable.** errors go to stderr, exit codes are non-zero on failure.

## sponsor

<p align="center">
  <strong>help keep pixl independent.</strong>
  <br>
  if pixl makes your workflow a little better, consider supporting its continued development.
  <br>
  your support helps make room for maintenance, testing, better documentation and thoughtful improvements.
</p>

<p align="center">
  <a href="https://github.com/sponsors/programmersd21">
    <img src="https://img.shields.io/badge/sponsor_on_github-support_pixl-ea4aaa?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="sponsor pixl on GitHub">
  </a>
</p>

<p align="center">
  sponsorship is completely optional. using pixl, sharing it, reporting bugs and contributing code are just as appreciated.
</p>

## install

### cargo

requires rust 1.88 or later, plus the build prerequisites below.

```sh
cargo build --release -p pixl-cli
```

the installed executable is `pixl`, found at `target/release/pixl`.

### aur

on arch linux, install the prebuilt binary package:

```sh
yay -S pixl-bin
```

or with paru:

```sh
paru -S pixl-bin
```

### build prerequisites

| requirement | when it is needed |
|:--|:--|
| rust 1.88 or later | building from source |
| cargo | installing and running pixl |
| network access | fetching crates on the first build |

## quick start

launch the tool on a file:

```sh
pixl input.png -resize 1920x1080 output.webp
```

or chain operations in order:

```sh
pixl input.png -grayscale -flip h output.qoi
pixl input.png -blur 0x8 output.png
pixl input.png -crop 800x600+0+0 output.png
pixl input.png -rotate 90 output.png
```

inspect and compare:

```sh
pixl identify input.png
pixl compare original.png modified.png
```

run `pixl --help` for every operation.

### useful commands

```sh
pixl photo.png -resize 800x0 smaller.png
pixl photo.png -gamma 220 -contrast 30 output.png
pixl photo.png -composite overlay.png+10+10 output.png
pixl photo.png -append other.png+h output.png
pixl photo.png -gradient 800x400+#ff0000ff+#0000ffff output.png
```

### command-line reference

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

## features

| capability | details |
|:--|:--|
| nine formats | png, jpeg, webp, bmp, gif, qoi, tga and pnm; ico decoding |
| geometry | resize, crop, rotate, flip, append |
| colour | grayscale, brightness, contrast, gamma, gradient |
| filtering | gaussian blur, sharpen |
| compositing | source-over alpha composite at an offset |
| inspection | `identify` for dimensions, `compare` for channel deltas |
| safety | dimension and pixel limits before allocation |
| simd | runtime detection with portable scalar fallback |
| parallelism | one global rayon pool, no nested pools |

## commands

| command | what it does |
|:--|:--|
| `pixl <input> [ops] <output>` | apply operations in order and write the output |
| `pixl identify <input>...` | show dimensions, format and byte count |
| `pixl compare <first> <second>` | show differing bytes and the largest channel delta |
| `pixl --help` | list all operations |
| `pixl --version` | print the version |

### formats

| format | decode | encode | note |
|:--|:--:|:--:|:--|
| png | yes | yes | rgba8 round trip tested |
| jpeg | yes | yes | alpha composited onto white |
| webp | yes | yes | through `image` |
| bmp | yes | yes | rgba8 round trip tested |
| gif | yes | yes | first frame only, static output |
| qoi | yes | yes | through `qoi` |
| tga | yes | yes | selected by file extension; no magic signature |
| pnm | yes | yes | portable anymap; pnm and ppm extensions |
| ico | yes | no | decode-only |

## how it works

```mermaid
flowchart TD
    A["input file"] --> B{"detect format"}
    B --> C["decode to rgba8"]
    C --> D["operations in order"]
    D --> E["encode to chosen format"]
    E --> F["output file"]
```

URL fetching is not used. transcription, processing and encoding all happen on your machine.

## design

decoding always produces rgba8, so operations never branch on the source format. dimensions and pixel limits are checked before decoding; decoder allocation limits are also configured, though codec-level limits are not a complete sandbox. resize and blur filter premultiplied alpha to avoid transparent-edge colour fringes. resize uses precomputed coefficients with runtime cpu detection, and blur is a separable convolution.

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

llms assisted with implementation and documentation. run the full check suite before treating this revision as release-ready. see [ai_policy.md](AI_POLICY.md).

## license

licensed under either of [mit](LICENSE-MIT) or [apache 2.0](LICENSE-APACHE), at your option.

---

built for people who like small, correct tools.

[source code](https://github.com/programmersd21/pixl) |
[report an issue](https://github.com/programmersd21/pixl/issues) |
[ai policy](AI_POLICY.md)
