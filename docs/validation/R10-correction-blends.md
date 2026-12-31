# R10: blend modes on correction layers

**Inferred, not verified against controlled CSP exports.** [V6b](V6b-generated-layers.md)
checks the filters. Here the question is how to combine a filter's result
with the backdrop when `LayerComposite` is not Normal.

## Synthetic regression

Run `cargo test -p csp-format --lib correction_blends`. The test builds a
4 × 1 canvas in memory. On a backdrop of [64, 161, 191, 128], an opaque
magenta gradient stop in Overlay gives RGB [128, 67, 255]. At half layer
opacity the expected RGBA is [96, 114, 223, 128]. At the pixel with a
half-strength mask, the previous implementation gave [112, 121, 207, 128]
instead of [80, 137, 207, 128]. It recorded the mode but did not apply it.

The test also covers transparent and partly transparent gradient stops,
clipped Invert with Multiply, and Normal. The expected values check the
proposed rule, not CSP output.

## Supporting observations

An earlier local prototype compared this rule on and off with all other
settings fixed. Of 50 read-only documents, 39 rendered identically. For
the 45 companion PNGs matching the canvas size, RGB8 PSNR on white without
ICC conversion improved in 9 cases, stayed unchanged in 35 and fell by
0.0024 dB in one. Median PSNR rose from 40.48 to 42.56 dB.

The other five PNGs had different dimensions. One render changed; its
score fell by 0.0125 dB for an estimated crop. Companion PNGs need not
represent the saved document state. Controlled CSP exports would help
check Hard Mix, glow modes and gradient stops with varying alpha.
