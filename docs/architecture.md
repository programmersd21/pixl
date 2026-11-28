# how pixl works

pixl reads a file, turns it into one internal format, applies your operations in order, then writes the result. this page explains each step in plain language.

## the pipeline

```mermaid
flowchart TD
    a["input file"] --> b["detect format"]
    b --> c["decode to rgba8"]
    c --> d["operations in order"]
    d --> e["encode to chosen format"]
    e --> f["output file"]
```

## one internal format

every decoded image becomes rgba8. that means four 8-bit values per pixel: red, green, blue and alpha. alpha is how transparent a pixel is, with 255 meaning solid and 0 meaning invisible.

working in one format keeps the operations simple. a crop does not need to know whether the input was a jpeg or a qoi, because by that point it is already rgba8.

## safety before allocation

image files are untrusted input. a small file can claim to describe a huge image, so pixl checks dimensions and pixel counts before it allocates memory. if a file asks for too much, you get an error instead of a process that consumes all your memory.

zero-width or zero-height images are rejected. this avoids edge cases where an operation has no pixels to work with.

## resizing

resizing uses `fast_image_resize`, which chooses the best available cpu instructions at runtime. it has a portable path too, so the same binary works on machines without simd support. the default filter is lanczos3, which keeps edges clean when shrinking photos.

## blur and sharpen

blur is a separable gaussian convolution. that means it blurs rows first, then columns, which is much cheaper than blurring in two dimensions at once. sharpen uses a blurred copy as an unsharp mask. both operations reject extreme sigma values so a single argument cannot request an enormous kernel.

## parallelism

pixel loops that can run independently use rayon's global thread pool. one pool is shared, and pixl never starts nested pools. small images do not benefit from parallelism, but the same code handles them correctly.

## what is not here

pixl 0.1 is deliberately small. there is no processing graph, no plugin system, no animated gif support and no icc profile preservation. operations run immediately and in order, which makes results easy to predict and easy to debug.
