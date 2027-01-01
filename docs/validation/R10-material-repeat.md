# R10: repeated image materials

**Inferred, not verified against controlled CSP exports.** The old renderer
drew a single transformed rectangle. Some companion PNGs showed periodic
detail outside it. Folding the difference from a render without the material
onto a grid revealed a pattern matching the transformed original. In these
cases the big-endian words at +16 and +20 in the 184-byte
`ResizableImageInfo` were (1, 3). Their individual meanings are unknown.

## Scope

For an upright rectangle with both scales in (0.5, 1], round the top-left
including the layer offset, ceil each side length, and draw one period at
canvas resolution. Repeat it on both axes before downsampling. This applies
only to the observed header, periods fitting the canvas and canvases within
the existing 40 MP limit for full-size work buffers. Apply borders and
tones to the repeated image before downsampling. Stored pixels still
take precedence over generation from the original.

Keep single placement for other cases. In particular, repeating a strongly
reduced material with bilinear sampling dropped one direct match from
45.39 to 34.38 dB. Box prefiltering only recovered it to 42.82 dB.

## Reproduction

`cargo test --locked -p csp-format --lib repeat` uses synthetic inputs only.
The render test places the first copy entirely off the canvas, checks every
pixel against a 3 × 2 pattern with a known offset, and checks that the
half-size view matches downsampling the full result. The placement test
rejects other flags, flips, degenerate or distorted rectangles and scales
outside the supported range.

The [layer settings tests](R10-layer-settings.md) also exercise repeat
with a border and with layer colour enabled.

## Earlier local comparison

The following measurements are from a prototype with other renderer changes
held constant (correction blending and sparse rendering), **not** a benchmark
of this standalone patch against main. Only repeat was toggled. Of 50
read-only documents, 39 RGBA hashes and all 50 render reports were unchanged.

- Of 45 same-size PNG pairs scored in RGB8 on white without ICC conversion,
  eight improved in PSNR and 37 renders were byte-identical. Median PSNR
  rose from 42.56 to 45.78 dB and median channel MAE fell from 0.834 to
  0.677. These scores do not measure agreement with the embedded preview.
- Five other sizes were excluded. Three changed: one estimated crop improved
  and two scored worse. A one-pixel shift in estimated alignment could
  reverse that conclusion. Independent export coordinates would be needed
  to interpret these cases; the renderer applies no such shift.
