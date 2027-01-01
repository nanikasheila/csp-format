//! Synthetic regressions for layer settings and clipping (R10, R17.4).
use csp_format::{
    ClipFile, NewCanvas, Result, RgbaImage,
    animation::{Affine, FrameState, LayerTransform},
    database::{
        SqlValue::{Blob, Integer as I},
        add_column,
    },
    edit::NewLayer,
    effect::{Border, LayerEffects},
    render::{BlendMode, RenderOptions, render, render_frame},
};

fn canvas() -> Result<ClipFile> {
    ClipFile::create(&NewCanvas { width: 8, height: 4, paper: None, ..Default::default() })
}

fn solid(w: u32, color: [u8; 4]) -> RgbaImage {
    let mut image = RgbaImage::new(w, 4);
    image.fill(color);
    image
}

fn draw(file: &ClipFile) -> Result<RgbaImage> {
    Ok(render(file, Default::default())?.0)
}

fn red(file: &mut ClipFile, id: i64) -> Result<()> {
    file.set_layer_values(
        id,
        [
            ("DrawColorEnable", I(1)),
            ("DrawColorMainRed", I(0xffff_ffff)),
            ("DrawColorMainGreen", I(0)),
            ("DrawColorMainBlue", I(0)),
        ],
    )?;
    assert_eq!(file.layers.get(id).unwrap().color("DrawColorMain"), Some([255, 0, 0]));
    Ok(())
}

fn border(file: &mut ClipFile, id: i64) -> Result<()> {
    for key in ["LayerEffectInfo", "LayerEffectAttached"] {
        add_column(file.database(), "Layer", key)?;
    }
    let mut e = LayerEffects { version: 2, sections: vec![("EffectEdge".into(), vec![0; 24])] };
    e.set_border(Border { enabled: true, width: 1., color: [255; 3] })?;
    file.set_layer_values(id, [("LayerEffectInfo", Blob(e.to_bytes())), ("LayerEffectAttached", I(1))])
}

fn material(repeat: bool, dx: i64) -> Result<(ClipFile, i64)> {
    let mut file = canvas()?;
    let id = file.add_raster_layer("material", &solid(4, [0, 0, 0, 255]), (0, 0))?;
    let mip = file.layers.get(id).unwrap().render_mipmap;
    for col in ["ResizableOriginalMipmap", "ResizableImageInfo"] {
        add_column(file.database(), "Layer", col)?;
    }
    let mut info = vec![0u8; 120];
    for (i, v) in [120u32, 16, 4, 0, repeat as u32, 3 * repeat as u32, 2, 2, 4, 4].into_iter().enumerate() {
        info[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    for (i, v) in [1f64, 1., 0., 2., 2., 2., 2.].into_iter().enumerate() {
        info[40 + i * 8..48 + i * 8].copy_from_slice(&v.to_be_bytes());
    }
    for v in [0f64, 0., 4., 0., 0., 4., 4., 4.] {
        info.extend(v.to_be_bytes());
    }
    file.set_layer_values(
        id,
        [
            ("LayerRenderMipmap", I(0)),
            ("ResizableOriginalMipmap", I(mip)),
            ("ResizableImageInfo", Blob(info)),
            ("LayerOffsetX", I(dx)),
        ],
    )?;
    Ok((file, id))
}

#[test]
fn single_material_color() -> Result<()> {
    check_material_color(false)
}

#[test]
fn repeated_material_color() -> Result<()> {
    check_material_color(true)
}

fn check_material_color(repeat: bool) -> Result<()> {
    let (mut file, id) = material(repeat, 0)?;
    let before = draw(&file)?;
    red(&mut file, id)?;
    let after = draw(&file)?;
    border(&mut file, id)?;
    let with_edge = draw(&file)?;
    assert_eq!(before.pixel(1, 1), [0, 0, 0, 255]);
    assert_eq!(with_edge.pixel(1, 1), [255, 0, 0, 255]);
    assert_eq!(after.pixel(1, 1), [255, 0, 0, 255]);
    let outside = if repeat { [255, 0, 0, 255] } else { [0; 4] };
    assert_eq!(after.pixel(7, 1), outside);
    assert_eq!(with_edge.pixel(7, 1), outside);
    Ok(())
}

#[test]
fn repeat_precedes_border() -> Result<()> {
    let (mut file, id) = material(true, -8)?;
    let before = draw(&file)?;
    border(&mut file, id)?;
    let after = draw(&file)?;
    assert_eq!(before.pixels, solid(8, [0, 0, 0, 255]).pixels);
    assert_eq!(after.pixels, before.pixels);
    Ok(())
}

#[test]
fn repeated_material_uses_the_canvas_tone_grid() -> Result<()> {
    let (mut file, id) = material(true, -8)?;
    let tone = fixed_tone(&mut file, id)?;
    let expected = tone.draw(&solid(8, [0, 0, 0, 255]), (0, 0));
    assert!(expected.pixels.contains(&255));
    assert_eq!(draw(&file)?.pixels, expected.pixels);
    Ok(())
}

fn fixed_tone(file: &mut ClipFile, id: i64) -> Result<csp_format::tone::Tone> {
    for key in ["LayerEffectInfo", "LayerEffectAttached"] {
        add_column(file.database(), "Layer", key)?;
    }
    // A fixed 50% screen with a three-pixel period across four-pixel tiles.
    let mut tone = vec![0; 76];
    for (offset, word) in [(0, 1u32), (12, 1), (16, 2), (20, 50)] {
        tone[offset..offset + 4].copy_from_slice(&word.to_be_bytes());
    }
    tone[4..12].copy_from_slice(&300f64.to_be_bytes());
    tone[24..32].copy_from_slice(&100f64.to_be_bytes());
    let settings = csp_format::tone::Tone::parse(&tone).unwrap();
    let effects = LayerEffects { version: 2, sections: vec![("EffectTone".into(), tone)] };
    file.set_layer_values(id, [("LayerEffectInfo", Blob(effects.to_bytes())), ("LayerEffectAttached", I(1))])?;
    Ok(settings)
}

#[test]
fn clipped_folder_preserves_alpha() -> Result<()> {
    let mut f = canvas()?;
    let mut base = solid(4, [0, 0, 0, 255]);
    base.set_pixel(1, 1, [0, 0, 0, 128]);
    f.add_raster_layer("base", &base, (0, 0))?;
    let folder = f.add_layer(f.canvas.root_folder, NewLayer::Folder, "clip")?;
    let child = f.add_layer(folder, NewLayer::Raster, "red")?;
    f.set_layer_pixels(child, &solid(8, [255, 0, 0, 255]), (0, 0))?;
    f.set_layer_clipping(folder, true)?;
    let alpha = |img: RgbaImage| [0, 1, 7].map(|x| img.pixel(x, 1)[3]);
    assert_eq!(alpha(draw(&f)?), [255, 128, 0]);
    f.set_layer_blend(folder, BlendMode::PassThrough)?;
    let clipped = draw(&f)?;
    assert_eq!(clipped.pixel(1, 1), [255, 0, 0, 128]);
    assert_eq!(alpha(clipped), [255, 128, 0]);
    f.set_layer_blend(child, BlendMode::Multiply)?;
    assert_eq!(draw(&f)?.pixel(1, 1), [0, 0, 0, 128]);
    Ok(())
}

// The pass-through base rule in docs/spec/03 is inferred.
#[test]
fn folder_as_clip_base() -> Result<()> {
    let mut f = canvas()?;
    f.add_raster_layer("backdrop", &solid(8, [255; 4]), (0, 0))?;
    let folder = f.add_layer(f.canvas.root_folder, NewLayer::Folder, "base")?;
    let child = f.add_layer(folder, NewLayer::Raster, "red")?;
    f.set_layer_pixels(child, &solid(4, [255, 0, 0, 255]), (0, 0))?;
    let clip = f.add_raster_layer("green", &solid(8, [0, 255, 0, 255]), (0, 0))?;
    f.set_layer_clipping(clip, true)?;
    assert_eq!(draw(&f)?.pixel(7, 1), [255; 4]);
    f.set_layer_blend(folder, BlendMode::PassThrough)?;
    let image = draw(&f)?;
    assert_eq!(image.pixel(0, 1), [0, 255, 0, 255]);
    assert_eq!(image.pixel(7, 1), [255; 4]);
    f.set_layer_opacity(folder, 0.5)?;
    f.set_layer_opacity(child, 0.5)?;
    // The clip covers 25% of a [255,191,191] backdrop.
    assert_eq!(draw(&f)?.pixel(0, 1), [191, 207, 143, 255]);
    f.set_layer_visible(child, false)?;
    assert_eq!(draw(&f)?.pixel(0, 1), [255; 4]);
    Ok(())
}

#[test]
fn nested_pass_through_base_excludes_the_backdrop() -> Result<()> {
    let mut file = canvas()?;
    let white = file.add_raster_layer("backdrop", &solid(8, [255; 4]), (0, 0))?;
    let outer = file.add_layer(file.canvas.root_folder, NewLayer::Folder, "outer")?;
    let inner = file.add_layer(outer, NewLayer::Folder, "inner")?;
    for folder in [inner, outer] {
        file.set_layer_blend(folder, BlendMode::PassThrough)?;
    }
    let child = file.add_layer(inner, NewLayer::Raster, "red")?;
    file.set_layer_pixels(child, &solid(4, [255, 0, 0, 128]), (0, 0))?;
    let clip = file.add_raster_layer("green", &solid(8, [0, 255, 0, 255]), (0, 0))?;
    file.set_layer_clipping(clip, true)?;
    let over_white = draw(&file)?;
    assert_eq!(over_white.pixel(7, 1), [255; 4]);
    assert_eq!(over_white.pixel(0, 1), [127, 191, 63, 255]);
    file.set_layer_visible(white, false)?;
    let over_clear = draw(&file)?;
    assert_eq!(over_clear.pixel(7, 1), [0; 4]);
    assert_eq!(over_clear.pixel(0, 1), [0, 255, 0, 128]);
    // A half-strength mask limits both the base and the clipped layer once.
    let mask = file.add_raster_layer("mask", &solid(2, [0, 0, 0, 128]), (0, 0))?;
    file.set_layer_visible(mask, false)?;
    let mipmap = file.layers.get(mask).unwrap().render_mipmap;
    file.set_layer_values(outer, [("LayerVisibility", I(3)), ("LayerLayerMaskMipmap", I(mipmap))])?;
    let masked = draw(&file)?;
    assert_eq!(masked.pixel(0, 1), [0, 255, 0, 64]);
    assert_eq!(masked.pixel(3, 1), [0; 4]);
    Ok(())
}

fn gradient(f: &mut ClipFile, parent: i64) -> Result<i64> {
    let id = f.add_layer(parent, NewLayer::Raster, "gradient")?;
    add_column(f.database(), "Layer", "GradationFillInfo")?;
    let m = u32::MAX;
    let words = |a: &[u32]| a.iter().flat_map(|n| n.to_be_bytes()).collect::<Vec<_>>();
    let name = |s: &str| {
        (s.len() as u32)
            .to_be_bytes()
            .into_iter()
            .chain(s.encode_utf16().flat_map(u16::to_be_bytes))
            .collect::<Vec<_>>()
    };
    let mut data = words(&[0, 2]);
    data.extend(name("GradationData"));
    data.extend(words(&[72, 16, 28, 2, 16, 0, 0, 0, m, 0, 0, 0, m, m, m, m, 0, 32768, 0]));
    data.extend(name("GradationSetting"));
    data.extend(words(&[68, 0, 1]));
    for v in [7f64, 7., 0., 0.5, 0., 7.5, 0.] {
        data.extend(v.to_be_bytes());
    }
    let n = data.len() as u32;
    data[..4].copy_from_slice(&n.to_be_bytes());
    f.set_layer_values(id, [("LayerRenderMipmap", I(0)), ("GradationFillInfo", Blob(data))])?;
    Ok(id)
}

#[test]
fn gradient_camera() -> Result<()> {
    let mut f = canvas()?;
    let folder = f.add_layer(f.canvas.root_folder, NewLayer::Folder, "camera")?;
    gradient(&mut f, folder)?;
    let original = draw(&f)?;
    let mut state = FrameState::default();
    state.cameras.insert(folder, Affine([1., 0., 2., 0., 1., 0.]));
    let (moved, report) = render_frame(&f, &state, Default::default())?;
    assert_eq!(report.gradient_layers, 1);
    assert_ne!(original.pixel(0, 1), original.pixel(2, 1));
    let mut comparison = canvas()?;
    let camera = comparison.add_layer(comparison.canvas.root_folder, NewLayer::Folder, "camera")?;
    let raster = comparison.add_layer(camera, NewLayer::Raster, "same pixels")?;
    comparison.set_layer_pixels(raster, &original, (0, 0))?;
    state.cameras.clear();
    state.cameras.insert(camera, Affine([1., 0., 2., 0., 1., 0.]));
    let control = render_frame(&comparison, &state, Default::default())?.0;
    assert_eq!(control.pixel(0, 1), original.pixel(2, 1));
    assert_eq!(moved.pixels, control.pixels);
    Ok(())
}

#[test]
fn gradient_color() -> Result<()> {
    let mut f = canvas()?;
    let root = f.canvas.root_folder;
    let id = gradient(&mut f, root)?;
    assert_eq!(draw(&f)?.pixel(0, 1), [0, 0, 0, 255]);
    red(&mut f, id)?;
    assert_eq!(draw(&f)?.pixel(0, 1), [255, 0, 0, 255]);
    Ok(())
}

#[test]
fn identity_keyframe() -> Result<()> {
    let mut f = canvas()?;
    let id = f.add_raster_layer("ink", &solid(4, [0, 0, 0, 255]), (0, 0))?;
    red(&mut f, id)?;
    border(&mut f, id)?;
    let before = draw(&f)?;
    let mut state = keyframe(&mut f, id, 0.)?;
    let (after, _) = render_frame(&f, &state, Default::default())?;
    assert_eq!(after.pixels, before.pixels);
    state.transforms.get_mut(&id).unwrap().map = Affine([1., 0., 2., 0., 1., 0.]);
    let (translated, report) = render_frame(&f, &state, Default::default())?;
    assert_eq!(translated.pixel(3, 1), [255, 0, 0, 255]);
    assert_eq!(translated.pixel(6, 1), [255; 4]);
    assert_eq!(report.effects.get("EffectEdge"), Some(&1));
    Ok(())
}

fn keyframe(f: &mut ClipFile, id: i64, dx: f64) -> Result<FrameState> {
    for name in ["TimeLineOriginalMipmap", "TimeLineLayerKeyFrameEnabled"] {
        add_column(f.database(), "Layer", name)?;
    }
    let mipmap = f.layers.get(id).unwrap().render_mipmap;
    f.set_layer_values(
        id,
        [("TimeLineOriginalMipmap", I(mipmap)), ("TimeLineLayerKeyFrameEnabled", I(1)), ("LayerRenderMipmap", I(0))],
    )?;
    let mut state = FrameState::default();
    state.transforms.insert(id, LayerTransform { map: Affine([1., 0., dx, 0., 1., 0.]), opacity: None });
    Ok(state)
}

#[test]
fn keyframed_tone_is_filtered_at_preview_size() -> Result<()> {
    let mut f = canvas()?;
    let id = f.add_raster_layer("ink", &solid(8, [0, 0, 0, 255]), (0, 0))?;
    fixed_tone(&mut f, id)?;
    let options = RenderOptions { scale: 0.25, size: None };
    let original = render(&f, options)?.0;
    let mut state = keyframe(&mut f, id, 0.)?;
    assert_eq!(render_frame(&f, &state, options)?.0.pixels, original.pixels);
    state.transforms.get_mut(&id).unwrap().map = Affine([1., 0., 4., 0., 1., 0.]);
    let moved = render_frame(&f, &state, options)?.0;
    assert_eq!(moved.pixel(1, 0), original.pixel(0, 0));
    Ok(())
}

#[test]
fn keyframe_moves_the_mask_with_or_without_a_border() -> Result<()> {
    let mut f = canvas()?;
    let mask = f.add_raster_layer("mask", &solid(3, [0, 0, 0, 255]), (0, 0))?;
    f.set_layer_visible(mask, false)?;
    let mipmap = f.layers.get(mask).unwrap().render_mipmap;
    let id = f.add_raster_layer("ink", &solid(8, [0, 0, 0, 255]), (0, 0))?;
    f.set_layer_values(id, [("LayerVisibility", I(3)), ("LayerLayerMaskMipmap", I(mipmap))])?;
    let state = keyframe(&mut f, id, 3.)?;
    for edge in [false, true] {
        if edge {
            border(&mut f, id)?;
        }
        let (image, report) = render_frame(&f, &state, Default::default())?;
        assert_eq!(report.masked, 1);
        assert_eq!(image.pixel(4, 1), [0, 0, 0, 255]);
        assert_eq!(image.pixel(0, 1), [0; 4]);
        // The white border has half coverage two pixels from the ink.
        assert_eq!(image.pixel(1, 1), if edge { [255, 255, 255, 128] } else { [0; 4] });
        assert_eq!(image.pixel(6, 1), if edge { [255; 4] } else { [0; 4] });
    }
    Ok(())
}

#[test]
fn unreadable_gradient_falls_back_to_moving_pixels() -> Result<()> {
    let mut f = canvas()?;
    let id = f.add_raster_layer("ink", &solid(4, [0, 0, 0, 255]), (0, 0))?;
    add_column(f.database(), "Layer", "GradationFillInfo")?;
    f.set_layer_value(id, "GradationFillInfo", Blob(vec![0; 8]))?;
    let state = keyframe(&mut f, id, 2.)?;
    let image = render_frame(&f, &state, Default::default())?.0;
    assert_eq!(image.pixel(0, 1), [0; 4]);
    assert_eq!(image.pixel(5, 1), [0, 0, 0, 255]);
    Ok(())
}

#[test]
fn correction_in_pass_through_folder_can_anchor_a_clip() -> Result<()> {
    let mut f = canvas()?;
    f.add_raster_layer("paper", &solid(8, [255; 4]), (0, 0))?;
    let folder = f.add_layer(f.canvas.root_folder, NewLayer::Folder, "base")?;
    f.set_layer_blend(folder, BlendMode::PassThrough)?;
    let id = f.add_layer(folder, NewLayer::Raster, "invert")?;
    add_column(f.database(), "Layer", "FilterLayerInfo")?;
    f.set_layer_values(
        id,
        [("LayerType", I(4096)), ("LayerRenderMipmap", I(0)), ("FilterLayerInfo", Blob(vec![0, 0, 0, 6, 0, 0, 0, 0]))],
    )?;
    let green = f.add_raster_layer("green", &solid(8, [0, 255, 0, 255]), (0, 0))?;
    f.set_layer_clipping(green, true)?;
    assert_eq!(draw(&f)?.pixel(0, 1), [0, 255, 0, 255]);
    Ok(())
}
