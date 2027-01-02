//! The software renderer does not smooth scaled bitmaps, so they are reduced
//! here to the exact size they have on screen.

use std::path::Path;

use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::{App, MainWindow};

const LOGO_SIZE: f32 = 19.0;
const LARGE_LOGO_SIZE: f32 = 44.0;
const SERVER_ICON_SIZE: f32 = 20.0;
/// In the table of the theme that looks like the client of SA-MP.
const SMALL_ICON_SIZE: f32 = 14.0;

pub fn load(window: &MainWindow, scale: f32) {
    let app = window.global::<App>();
    let size = |size: f32| (size * scale).round() as u32;
    app.set_logo(reduce(app.get_logo_source(), size(LOGO_SIZE)));
    app.set_logo_large(reduce(app.get_logo_source(), size(LARGE_LOGO_SIZE)));
    app.set_omp_icon(reduce(app.get_omp_source(), size(SERVER_ICON_SIZE)));
    app.set_samp_icon(reduce(app.get_samp_source(), size(SERVER_ICON_SIZE)));
    app.set_omp_small(reduce(app.get_omp_source(), size(SMALL_ICON_SIZE)));
    app.set_samp_small(reduce(app.get_samp_source(), size(SMALL_ICON_SIZE)));
}

fn reduce(image: Image, size: u32) -> Image {
    let Some(source) = image.to_rgba8_premultiplied() else { return image };
    let (width, height) = (source.width(), source.height());
    if size == 0 || size >= width.min(height) {
        return image;
    }
    let whole = Area { x: 0.0, y: 0.0, width: width as f32, height: height as f32 };
    Image::from_rgba8_premultiplied(resample(&source, whole, size, size))
}

/// An image that covers that size, cut at its edges if it has another shape,
/// and with round corners.
pub fn cover(file: &Path, width: u32, height: u32, radius: f32) -> Option<Pixels> {
    let source = Image::load_from_path(file).ok()?.to_rgba8_premultiplied()?;
    let (source_width, source_height) = (source.width() as f32, source.height() as f32);
    if width == 0 || height == 0 || source_width < 1.0 || source_height < 1.0 {
        return None;
    }
    let ratio = (source_width / width as f32).min(source_height / height as f32);
    let size = (ratio * width as f32, ratio * height as f32);
    let area = Area {
        x: (source_width - size.0) / 2.0,
        y: (source_height - size.1) / 2.0,
        width: size.0,
        height: size.1,
    };
    let mut target = resample(&source, area, width, height);
    // How far the pixel is from the straight part of an edge.
    let distance = |position: u32, size: u32| {
        let center = position as f32 + 0.5;
        (radius - center.min(size as f32 - center)).max(0.0)
    };
    for (i, pixel) in target.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (distance(i as u32 % width, width), distance(i as u32 / width, height));
        let opacity = (radius + 0.5 - x.hypot(y)).clamp(0.0, 1.0);
        if opacity < 1.0 {
            let fade = |value: u8| (value as f32 * opacity).round() as u8;
            let Rgba8Pixel { r, g, b, a } = *pixel;
            *pixel = Rgba8Pixel { r: fade(r), g: fade(g), b: fade(b), a: fade(a) };
        }
    }
    Some(target)
}

pub type Pixels = SharedPixelBuffer<Rgba8Pixel>;

/// Part of an image, in its pixels.
struct Area {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

/// Averages the area of the source that each pixel covers.
fn resample(source: &Pixels, area: Area, width: u32, height: u32) -> Pixels {
    let pixels = source.as_slice();
    let mut target = Pixels::new(width, height);
    for (i, pixel) in target.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let mut sum = [0f32; 4];
        let mut total = 0f32;
        for (row, weight_y) in coverage(y, height, area.y, area.height, source.height()) {
            for (column, weight_x) in coverage(x, width, area.x, area.width, source.width()) {
                let source = pixels[(row * source.width() + column) as usize];
                let weight = weight_x * weight_y;
                total += weight;
                for (sum, value) in sum.iter_mut().zip([source.r, source.g, source.b, source.a]) {
                    *sum += value as f32 * weight;
                }
            }
        }
        let [r, g, b, a] = sum.map(|value| (value / total).round() as u8);
        *pixel = Rgba8Pixel { r, g, b, a };
    }
    target
}

/// Source pixels under one target pixel, and how much of each. The part of the
/// source to use starts at `offset`; `limit` is where the source ends.
fn coverage(
    position: u32,
    target: u32,
    offset: f32,
    length: f32,
    limit: u32,
) -> impl Iterator<Item = (u32, f32)> {
    let ratio = length / target as f32;
    let start = offset + position as f32 * ratio;
    let end = (start + ratio).min(limit as f32);
    (start as u32..(end.ceil() as u32).min(limit))
        .map(move |i| (i, (end.min(i as f32 + 1.0) - start.max(i as f32)).max(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_fills_its_place() {
        // Twice as wide: the sides, which are of another color, are cut.
        let mut source = Pixels::new(8, 4);
        for (i, pixel) in source.make_mut_slice().iter_mut().enumerate() {
            let side = !(2..6).contains(&(i % 8));
            *pixel = Rgba8Pixel { r: if side { 255 } else { 0 }, g: 100, b: 0, a: 255 };
        }
        for size in [2, 4, 30] {
            let area = Area { x: 2.0, y: 0.0, width: 4.0, height: 4.0 };
            let target = resample(&source, area, size, size);
            let expected = Rgba8Pixel { r: 0, g: 100, b: 0, a: 255 };
            assert!(target.as_slice().iter().all(|pixel| *pixel == expected), "{size}");
        }

        let logo = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/window-icon.png");
        let target = cover(&logo, 60, 20, 6.0).unwrap();
        assert_eq!((target.width(), target.height()), (60, 20));
        assert_eq!(target.as_slice()[0].a, 0);
        assert!(cover(Path::new("nope.png"), 60, 20, 6.0).is_none());
    }
}
