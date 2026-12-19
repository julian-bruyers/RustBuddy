use ab_glyph::{Font, FontRef, ScaleFont, point};
use anyhow::Result;
use std::fs;
use tiny_skia::{ColorU8, Pixmap};

pub fn build(path: &str) -> Result<()> {
    let bytes = fs::read(path)?;
    let font = FontRef::try_from_slice(&bytes)?;
    let dims = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut ico = vec![0u8, 0, 1, 0, dims.len() as u8, 0];
    let mut images = vec![];
    for n in dims {
        let k = 4;
        let w = n * k;
        let side = w as f32;
        let radius = side * 0.085;
        let corner = |z: f32| (z.abs() - (side / 2. - radius)).max(0.);
        let scale = font.as_scaled(side * 0.62);
        let mut pen = 0.;
        let mut mask = Pixmap::new(w * 2, w * 2).unwrap();
        let mut x0 = w * 2;
        let mut y0 = w * 2;
        let mut x1 = 0;
        let mut y1 = 0;
        for c in "RB".chars() {
            let mut g = scale.scaled_glyph(c);
            g.position = point(pen + side * 0.1, side);
            pen += scale.h_advance(g.id) + side * 0.025;
            let glyph = font.outline_glyph(g).unwrap();
            let min = glyph.px_bounds().min;
            glyph.draw(|x, y, a| {
                if a > 0.5 {
                    let (x, y) = (min.x as u32 + x, min.y as u32 + y);
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                    mask.pixels_mut()[(y * w * 2 + x) as usize] =
                        ColorU8::from_rgba(30, 32, 32, 255).premultiply();
                }
            });
        }
        let mut pix = Pixmap::new(n, n).unwrap();
        let aspect = (y1 - y0 + 1) as f32 / (x1 - x0 + 1) as f32;
        let (bw, bh) = (side * 0.79, side * 0.79 * aspect);
        for y in 0..n {
            for x in 0..n {
                let mut a = [0u32; 4];
                for j in 0..k {
                    for i in 0..k {
                        let u = (x * k + i) as f32 + 0.5 - side / 2.;
                        let v = (y * k + j) as f32 + 0.5 - side / 2.;
                        if corner(u).hypot(corner(v)) > radius {
                            continue;
                        }
                        let sx = (x0 as f32 + (u / bw + 0.5) * (x1 - x0 + 1) as f32) as u32;
                        let sy = (y0 as f32 + (v / bh + 0.5) * (y1 - y0 + 1) as f32) as u32;
                        let rgb = if mask.pixel(sx, sy).is_some_and(|p| p.alpha() > 0) {
                            [30, 32, 32]
                        } else {
                            [205, 65, 43]
                        };
                        for l in 0..3 {
                            a[l] += rgb[l];
                        }
                        a[3] += 1;
                    }
                }
                if a[3] > 0 {
                    let f = |i: usize| (a[i] / a[3]) as u8;
                    pix.pixels_mut()[(y * n + x) as usize] =
                        ColorU8::from_rgba(f(0), f(1), f(2), (a[3] * 255 / (k * k)) as u8)
                            .premultiply();
                }
            }
        }
        let png = pix.encode_png()?;
        if n == 256 {
            fs::write("resources/icons/rustbuddy.png", &png)?;
        }
        if n == 32 {
            fs::write("resources/icons/window.rgba", pix.data())?;
        }
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * dims.len() + images.len()) as u32).to_le_bytes());
        images.extend(png);
    }
    ico.extend(images);
    fs::write("resources/icons/rustbuddy.ico", ico)?;
    Ok(())
}
