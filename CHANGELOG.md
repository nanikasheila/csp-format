# Changelog

All notable changes to the crates `csp-format`, `csp-assets`, `cspf` and the
Python package `csp-format`. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/) (before 1.0, breaking changes
raise the minor version).

## [Unreleased]

### Added

- `csp_format::render::render_with_visibility` overrides layer and folder
  visibility for a single render without editing the document.

### Fixed

- Rendering now uses the blend mode of a correction layer instead of
  treating it as Normal. The backdrop keeps its alpha.
- Layer colours apply to generated images, gradients, text and vectors.
  Repeated image materials keep their pattern under borders and tones.
- Clipping a pass-through folder preserves the base alpha. Using one as
  a clipping base excludes pixels contributed solely by the backdrop.
- Keyframed pixels keep their layer colour, tone, mask and border. Gradients
  follow their folder's 2D camera.

## [0.2.1] - 2026-12-25

Documentation only; the code is that of 0.2.0.

### Changed

- The READMEs say what was checked and what was not: how close rendering
  comes to CSP's previews (V3), and that gradient sets and materials were
  not loaded in CSP (W3). They no longer say that every rule was checked.
- How to align two versions of rusqlite (`cargo update --precise`).
- The specification, requirements and migration notes are brought up to date
  (name-studio has moved to these crates, csp-name-splitter is retired).
- `csp-format`: the module table of the API documentation lists `brush_style`.

## [0.2.0] - 2026-12-25

Update from 0.1.0 if your program reads files it did not make: 0.1.0 can be
ended by a broken file, and carries libraries with known vulnerabilities
(RUSTSEC-2026-0459, -0194, -0195).

### Security

- A broken or hostile file gives an error where it ended the process before:
  a column name or schema that is not UTF-8, a canvas or image of absurd
  size (the limit is `image::MAX_PIXELS`, 2^30 pixels), a block or document
  that unpacks to far more than its size, gradient stops past the end of the
  data (`csp-assets`), positions and ids at the ends of their range.
- `CmcFile::page_paths`, `page_thumbnail` and the like (and the Python
  `page_file_paths`) refuse a page link that leaves the work's folder;
  0.1.0 followed `..`. `CanvasNode::relative_path` is `None` for such a link,
  and the self-check reports it.
- Python: a broken file raises `CspFormatError` and nothing else
  (`__cause__` has the first error); a path that cannot be read still raises
  `OSError`.
- [SECURITY.md](SECURITY.md): what counts, and where to report it.

### Fixed

- `CmcFile::save` and `to_bytes` dropped changes made in SQL through
  `database()`; any change to rows, tables or columns is
  now saved, as `ClipFile` does. `ClipFile` also sees a column added alone.
- A file that cannot be opened is `Error::Io` with its `ErrorKind` and the
  path, not `Error::Format`.

### Added

- `ClipFile`, `CmcFile` and the other public types have `Debug`.
- `CmcFile::reload` reads the page list again after a change made in SQL.
- `RgbaImage::try_new`, `GrayImage::try_new` and `image::MAX_PIXELS`.
- Python: type information (`py.typed`), and `SubToolDb.close` / `with`.
- `csp-format`: `ClipFile::pressure_brush_style` (module `brush_style`) gives
  a copy of a brush style whose size follows the pen pressure one to one
  (minimum 0, a straight graph), registering `BrushEffectorGraphData` when the
  file has none. New vector lines drawn with it are as wide at each point as
  its width factor says; with a style whose size does not follow the pressure
  (the vector layers of the built-in templates), CSP drew every point at the
  full size.
- `csp-format`: what a writer of pages needed SQL of its own for.
  - 見開き: `ClipFile::make_double_page` (`story::make_double_page`,
    `story::set_thumbnail_canvas_size`, `story::SPREAD_FRAME_FLAG`,
    `story::SPREAD_CANVAS_FLAGS`) makes a single page's canvas that of a
    spread. The format is the new chapter `docs/spec/10-spread.md`.
  - The stored preview: `ClipFile::preview_png` / `set_preview`
    (`edit::preview_png`, `edit::set_preview`) read it and replace it by an
    image made some other way than `update_preview`, with its size.
  - Text: `ClipFile::layer_text` / `set_layer_text` (`story::layer_text`,
    `story::set_layer_text`) replace the text of a one-run text layer with its
    run length and without the image CSP cached for it.
  - Offscreens: `ClipFile::set_offscreen` replaces an offscreen's `Attribute`
    and, with pixels, its external chunk (a layer mask's levels, a canvas
    made wider). `model::LAYER_MASK_ENABLED` names the `LayerVisibility` bit,
    and `docs/spec/03-canvas-and-layers.md` says how a mask is written.
  - Rows by name: `database::row`, `first_row`, `update_row`, `update_rows`
    and `add_column`, for the columns that have no function of their own.
- `csp-assets`: write a sub tool from its settings. `SubToolDb::sut_parts`
  gives one sub tool's manager, node, settings rows and packed materials, and
  `build_sut` writes such parts as a `.sut` for CSP's サブツールの読み込み, each
  `Variant` column declared with the type CSP uses (`variant_column_type`,
  generated from `docs/assets/spec/subtool-columns.tsv` by
  `tools/assets/subtool_column_types.py`), so a value is stored as CSP stores it.

### Changed

- rusqlite 0.41 to 0.44 are accepted (`csp_format::rusqlite` is the one in
  use), so a program with a rusqlite of its own can share it.
- `csp-assets`: quick-xml 0.42 (its events are text now; material XML reads as before).
- Dependencies: the cargo group (#37) and `actions/download-artifact` 8.0.2 (#36).
- rusqlite 0.41 or later (its bundled SQLite fixes RUSTSEC-2026-0459 /
  CVE-2026-119375 in `libsqlite3-sys` 0.38). The minimum Rust version is now
  1.89, as rusqlite 0.41 needs it. `database::serialize` keeps taking
  `&Connection`: it asks SQLite for a copied image itself, since
  `Connection::serialize` now needs `&mut`.
- `docs/assets/spec/subtool-columns.tsv`: the value 2 of the length unit
  columns (`BrushSizeUnit`, `BrushInLengthUnit`...) is tens of pixels, not
  millimetres: CSP shows `BrushSize` 1.2 with unit 2 as 12.0 px and draws it
  as wide as 12 px on 600 and 1200 dpi canvases alike (W3c, checked for
  `BrushSizeUnit`).
- libz-sys 1.1.32 in `Cargo.lock` (RUSTSEC-2026-0418: its build script left
  environment variables in the build directory; found by the new audit job).
- Development and CI use the Rust version in `rust-toolchain.toml`. CI also
  looks for known vulnerabilities (`cargo audit`), runs with read-only
  permissions (only the release job may write), and uses Actions pinned by
  commit (`tools/release/workflow_pins.py` checks it). Dependabot proposes
  the updates of crates, Actions and the Rust version.
- The repository moved from `nanikasheila/CLIP_STUDIO_PAINT_Format` to
  `nanikasheila/csp-format`, so that its name matches the packages and does
  not carry the product name. GitHub forwards the old URLs. The repository
  and homepage links in the crate and PyPI metadata change with this
  release; the 0.1.0 pages keep the old links, which still work.

## [0.1.0] - 2026-10-26

First release.

### csp-format

- Read `.clip`: the CSFCHUNK container, the embedded SQLite database and its
  schema registry, the canvas and layer tree, raster pixels (colour, gray,
  1-bit, masks, mipmaps), vector data, text layers, layer effects, tone,
  gradient, correction and image material layers, the stored preview, and
  animation (timelines, cels, keyframes, the 2D camera, onion skin).
- Read `.cmc`: the page list in reading order and the work settings.
- Write: lossless saving (an unchanged file is byte-identical), new canvases
  and works with story info and nombre, editing pixels and layer attributes,
  adding and removing layers and folders, copying layers between files,
  page list edits, animation timeline and cel edits.
- Render the layers into an image; check every part of a file
  (`verify::check_clip`, `verify::check_cmc`); tell which CSP generation
  saved a file (`version`).

### csp-assets

- Sub tools (`.sut`) and tool databases (`.todb`), auto actions (`.las`,
  `.laf`), colour sets (`.cls`), gradient sets (`.sgs`), shortcut and
  modifier key settings, material folders, the C2F envelope of encrypted
  material data (never decrypted).

### cspf

- Commands to inspect, check, extract, render, create and edit files, and
  `cspf asset` for the files of `csp-assets`.
- Inputs are never replaced: a command refuses an output that is one of its
  inputs, by any path, symbolic link or hard link.

### Python

- `csp_format`: a reader with the standard library only, matching the Rust
  crate; `csp_format.assets` for the files of `csp-assets`.
- The sdist carries the tests and their synthetic files.

[Unreleased]: https://github.com/nanikasheila/csp-format/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/nanikasheila/csp-format/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/nanikasheila/csp-format/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/nanikasheila/csp-format/releases/tag/v0.1.0
