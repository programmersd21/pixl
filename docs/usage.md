# using pixl

pixl changes image files. you run one command, and it writes a new file. the original file is never changed.

## before you start

you need a terminal and a built pixl binary. see the [install section](../README.md#install) in the readme.

## the basic shape

most commands look like this:

```sh
pixl input.png operations output.webp
```

the first path is the file you already have. the last path is the new file pixl will create. everything in between changes the image. the format is chosen from the file extension you write, so `output.webp` creates a webp.

## a first example

```sh
pixl photo.png -resize 800x600 small.png
```

this reads `photo.png`, shrinks it to 800 by 600 pixels, and writes `small.png`.

## doing several things at once

operations run in the order you write them:

```sh
pixl photo.png -grayscale -crop 400x400+0+0 -blur 0x2 result.png
```

pixl makes the image grayscale first, then crops it, then blurs it. changing the order changes the result.

## keeping the shape of a photo

if you only know the width, use 0 for the height:

```sh
pixl photo.png -resize 800x0 smaller.png
```

pixl works out the height so the photo keeps its proportions. the same works with `0x800` for a fixed height.

## finding out what is in a file

```sh
pixl identify photo.png
```

this prints the width, height, format and size in bytes. you can pass several files at once.

## checking two files

```sh
pixl compare original.png edited.png
```

if the sizes match, pixl prints how many bytes differ and the largest difference in any colour channel. a result of zero means the files are identical after decoding.

## making an image from nothing

```sh
pixl photo.png -gradient 800x400+#89b4faff+#f5c2e7ff gradient.png
```

the two colours are written as eight hex digits: red, green, blue and alpha, two digits each. `#ff0000ff` is solid red. `#00000000` is fully transparent black.

## what to read next

the [command reference](commands.md) lists every operation with its value format. the [architecture notes](architecture.md) explain what happens inside pixl.
