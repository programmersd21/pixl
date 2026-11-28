# command reference

## commands

| command | purpose |
|:--|:--|
| `pixl <input> [ops] <output>` | apply operations in order and write a new file |
| `pixl identify <input>...` | print dimensions, format and byte count |
| `pixl compare <a> <b>` | print differing byte count and largest channel delta |
| `pixl --help` | print built-in help |
| `pixl --version` | print the installed version |

## operations

values with `+` in them should be quoted in shells where `+` is special. quoting them always is safe.

| flag | value | meaning | example |
|:--|:--|:--|:--|
| `-resize` | `wxh` | resize; 0 in one slot keeps the aspect ratio | `-resize 800x0` |
| `-crop` | `wxh+x+y` | crop a region starting at x, y from the top left | `-crop 800x600+0+0` |
| `-rotate` | degrees | 90, 180 or 270, clockwise | `-rotate 90` |
| `-flip` | `h` or `v` | mirror horizontally or vertically | `-flip v` |
| `-blur` | `0xsigma` | gaussian blur; bigger sigma means more blur | `-blur 0x8` |
| `-sharpen` | `sigmaxamount` | unsharp mask; amount from 0 to 10 | `-sharpen 1x2` |
| `-grayscale` | none | convert to grayscale and keep alpha | `-grayscale` |
| `-brightness` | `-255..255` | add a value to each colour channel | `-brightness 20` |
| `-contrast` | `-255..255` | adjust contrast; 0 leaves it unchanged | `-contrast 30` |
| `-gamma` | hundredths | `100` is no change, `220` is gamma 2.2 | `-gamma 220` |
| `-composite` | `file+x+y` | place one image over another at an offset | `-composite overlay.png+10+10` |
| `-append` | `file+h` or `file+v` | place two images side by side or stacked | `-append other.png+h` |
| `-gradient` | `wxh+color+color` | make a horizontal colour gradient | `-gradient 800x400+#ff0000ff+#0000ffff` |

## formats

the output format comes from the extension. these are supported:

| extension | format | notes |
|:--|:--|:--|
| `.png` | png | keeps alpha, lossless |
| `.jpg`, `.jpeg` | jpeg | no alpha; it is composited onto white |
| `.webp` | webp | lossy or lossless depending on encoder defaults |
| `.bmp` | bmp | simple, uncompressed |
| `.gif` | gif | one frame, limited colour palette |
| `.qoi` | qoi | small format, lossless |

## errors

pixl prints one line to stderr and exits with a non-zero status when something fails. common causes are an unknown format, a missing file, a crop outside the image, or a value that cannot be parsed. nothing is written when an operation fails.
