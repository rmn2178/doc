//! Static optical part of the BubuOS glass shader, ported from sdRoundRect,
//! Inner and KitInner. Copyright (c) 2026 hellomyfriend19, MIT (see LICENSE).
//! https://github.com/hellomyfriend19/BubuOS
//! Render one symmetric tile at construction. Windows stretches only the flat
//! spans, so magnification and resizing never run the shader on the UI thread.

use super::*;

fn cdf(z: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.2316419 * z.abs());
    let q = 0.3989423
        * (-0.5 * z * z).exp()
        * t
        * (0.31938154 + t * (-0.35656378 + t * (1.7814779 + t * (-1.8212559 + t * 1.3302745))));
    if z > 0.0 { 1.0 - q } else { q }
}

fn distance(x: f32, y: f32, half: f32, radius: f32) -> f32 {
    let k = ((half / radius.max(0.01) - 1.0) / 0.4).clamp(0.0, 1.0);
    let r = radius * (1.0 + 0.4 * k);
    let n = 2.0 + 0.96 * k;
    let a = x.abs() - half + r;
    let b = y.abs() - half + r;
    if a.min(b) > 0.0 {
        (a.powf(n) + b.powf(n)).powf(1.0 / n) - r
    } else {
        a.max(b) - r
    }
}

fn tile(radius: f32, scale: f32, light: bool, dock: bool, vertical: bool) -> IconImage {
    let inset = (radius * 1.4).ceil().max(14.0 * scale).ceil().min(160.0) as u32;
    let width = 2 * inset + 2;
    let half = (inset + 1) as f32 / scale;
    let r = radius / scale;
    let mut bgra = vec![0; (width * width * 4) as usize];
    for row in 0..=inset {
        for col in 0..=inset {
            let x = half - (col as f32 + 0.5) / scale;
            let y = half - (row as f32 + 0.5) / scale;
            let (x, y) = if vertical { (y, x) } else { (x, y) };
            let inner = |offset: f32, spread: f32, blur: f32| {
                cdf(
                    distance(x, y - offset, half - spread, (r - spread).max(0.0))
                        / (blur * 0.5).max(0.05),
                )
            };
            let pair = |d: f32, blur| inner(-d, -d, blur) + inner(d, -d, blur);
            let intensity = if dock {
                let lip = if light { 0.86 } else { 0.502 };
                0.086 * pair(16.0, 16.0) + lip * pair(2.5, 1.5)
            } else {
                0.25 * inner(0.0, 0.5, 0.5) + 0.051 * pair(40.0, 10.0)
            };
            // Premultiplied white over the live DWM backdrop.
            let a = (intensity.clamp(0.0, 1.0) * 255.0).round() as u8;
            for i in [row, width - 1 - row] {
                for j in [col, width - 1 - col] {
                    let index = ((i * width + j) * 4) as usize;
                    bgra[index..index + 4].fill(a);
                }
            }
        }
    }
    IconImage {
        width,
        height: width,
        bgra,
    }
}

// Device-scoped: do not share GPU surfaces across graphics recovery.
// Only the immutable tile is shared. Each visual owns its nine-grid brush.
#[derive(Clone, Default)]
pub(crate) struct GlassTiles(Rc<std::cell::RefCell<Vec<Tile>>>);
struct Tile {
    key: (u32, u32, bool, bool, bool),
    source: CompositionSurfaceBrush,
    inset: f32,
}

pub(super) fn brush(
    gfx: &Gfx,
    radius: f32,
    scale: f32,
    light: bool,
    dock: bool,
    edge: DockEdge,
) -> Result<CompositionBrush> {
    let vertical = edge != DockEdge::Bottom;
    let key = (
        radius.to_bits(),
        scale.to_bits(),
        light && dock,
        dock,
        vertical,
    );
    let cached = gfx
        .glass_tiles
        .0
        .borrow()
        .iter()
        .find(|t| t.key == key)
        .map(|t| (t.source.clone(), t.inset));
    let (source, inset) = if let Some(hit) = cached {
        hit
    } else {
        let image = tile(radius, scale, light, dock, vertical);
        let source = gfx.icon_brush(&image, image.width)?;
        source.SetStretch(CompositionStretch::Fill)?;
        let inset = (image.width / 2 - 1) as f32;
        let mut cache = gfx.glass_tiles.0.borrow_mut();
        if cache.len() >= 8 {
            cache.remove(0);
        }
        cache.push(Tile {
            key,
            source: source.clone(),
            inset,
        });
        (source, inset)
    };
    let grid = gfx.compositor.CreateNineGridBrush()?;
    grid.SetInsets(inset)?;
    grid.SetSource(&source)?;
    Ok(grid.cast()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_highlights_follow_orientation_and_palette() {
        for scale in [1.0, 1.5, 2.0] {
            let render = |light, vertical| tile(20.0 * scale, scale, light, true, vertical);
            let dark = render(false, false);
            let light = render(true, false);
            let side = render(true, true);
            let n = light.width as usize;
            let top = n / 2 * 4;
            assert!(light.bgra[top] > dark.bgra[top]);
            assert_eq!(light.bgra[top], side.bgra[top * n]);
            assert_eq!(light.bgra[top], light.bgra[(n - 1) * n * 4 + top]);
            assert_eq!(light.bgra[top * n + top], 0);
        }
    }
}
