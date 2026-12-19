use crate::config::Sight;
use crate::i18n::t;
use anyhow::{Context, Result, ensure};
use resvg::{
    tiny_skia::{ColorU8, Pixmap, Transform},
    usvg,
};

pub fn form_names() -> [&'static str; 6] {
    [
        t().dot,
        t().classic,
        t().circle,
        t().circle_dot,
        t().circle_cross,
        t().precision,
    ]
}
pub const FORMS: [&str; 6] = [
    include_str!("../resources/crosshairs/dot.svg"),
    include_str!("../resources/crosshairs/classic.svg"),
    include_str!("../resources/crosshairs/circle.svg"),
    include_str!("../resources/crosshairs/circle-dot.svg"),
    include_str!("../resources/crosshairs/circle-cross.svg"),
    include_str!("../resources/crosshairs/precision.svg"),
];

pub fn rgb(s: &str) -> Result<[u8; 3]> {
    let s = s.trim_start_matches('#');
    ensure!(
        s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()),
        t().bad_hex
    );
    let [_, r, g, b] = u32::from_str_radix(s, 16)?.to_be_bytes();
    Ok([r, g, b])
}
fn tree(svg: &str) -> Result<usvg::Tree> {
    let opt = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    Ok(usvg::Tree::from_str(svg, &opt)?)
}
pub fn validate(svg: &str) -> Result<()> {
    ensure!(svg.len() <= 128 * 1024, t().svg_size);
    let doc = roxmltree::Document::parse_with_options(
        svg,
        roxmltree::ParsingOptions {
            nodes_limit: 2048,
            ..Default::default()
        },
    )
    .context(t().svg_invalid)?;
    ensure!(doc.root_element().has_tag_name("svg"), t().svg_invalid);
    for n in doc.descendants().filter(|n| n.is_element()) {
        ensure!(
            n.ancestors().count() < 32
                && !matches!(
                    n.tag_name().name(),
                    "image"
                        | "script"
                        | "text"
                        | "filter"
                        | "use"
                        | "foreignObject"
                        | "pattern"
                        | "mask"
                )
                && !n
                    .attributes()
                    .any(|a| a.name() == "href" || a.name().starts_with("on")),
            t().svg_simple
        );
    }
    let tree_data = tree(svg).context(t().svg_invalid)?;
    ensure!(!tree_data.root().children().is_empty(), t().svg_empty);
    Ok(())
}
// Scale explicit stroke widths without inventing strokes on fill-only shapes.
fn adjust(svg: &str, percent: u16) -> Result<String> {
    let doc = roxmltree::Document::parse(svg)?;
    let mut replacements = Vec::new();
    for n in doc.descendants().filter(|n| n.is_element()) {
        let style = n.attribute("style").unwrap_or("");
        let mut width = false;
        for a in n.attributes() {
            if a.name() == "stroke-width" {
                width = true;
                let v = a.value().trim_end_matches("px");
                if let Ok(x) = v.parse::<f32>() {
                    replacements.push((a.range_value(), format!("{}", x * percent as f32 / 100.)));
                }
            }
            if a.name() == "style" {
                let mut rules = Vec::new();
                for rule in style.split(';') {
                    let mut r = rule.to_string();
                    if let Some((key, value)) = rule.split_once(':')
                        && key.trim() == "stroke-width"
                    {
                        width = true;
                        if let Ok(x) = value.trim().trim_end_matches("px").parse::<f32>() {
                            r = format!("stroke-width:{}", x * percent as f32 / 100.);
                        }
                    }
                    rules.push(r);
                }
                if !style.contains('&') && !style.contains(['"', '\'']) {
                    replacements.push((a.range_value(), rules.join(";")));
                }
            }
        }
        if n == doc.root_element() && !width {
            let idx = n.range().start
                + 1
                + svg[n.range().start + 1..]
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .context("SVG")?;
            replacements.push((
                idx..idx,
                format!(" stroke-width=\"{}\"", percent as f32 / 100.),
            ));
        }
    }
    let mut out = svg.to_string();
    replacements.sort_by_key(|r| r.0.start);
    for (range, s) in replacements.into_iter().rev() {
        out.replace_range(range, &s);
    }
    Ok(out)
}
pub fn bitmap(svg: &str, w: u32, h: u32, pad: u32) -> Result<Pixmap> {
    raster(&tree(svg)?, w, h, pad)
}
fn raster(tree_data: &usvg::Tree, w: u32, h: u32, pad: u32) -> Result<Pixmap> {
    let mut pm = Pixmap::new(w, h).context(t().bad_size)?;
    let scale = ((w - pad * 2) as f32 / tree_data.size().width())
        .min((h - pad * 2) as f32 / tree_data.size().height());
    let x = (w as f32 - tree_data.size().width() * scale) / 2.;
    let y = (h as f32 - tree_data.size().height() * scale) / 2.;
    resvg::render(
        tree_data,
        Transform::from_row(scale, 0., 0., scale, x, y),
        &mut pm.as_mut(),
    );
    Ok(pm)
}

// Only a new source or stroke width requires parsing the SVG.
pub struct Shape {
    tree: usvg::Tree,
    pub stroke: bool,
}
impl Shape {
    pub fn parse(s: &Sight) -> Result<Self> {
        fn stroked(group: &usvg::Group) -> bool {
            group.children().iter().any(|n| match n {
                usvg::Node::Path(p) => p.stroke().is_some(),
                usvg::Node::Group(g) => stroked(g),
                _ => false,
            })
        }

        let parsed = if s.stroke == 100 {
            tree(s.source())?
        } else {
            tree(&adjust(s.source(), s.stroke)?)?
        };
        let stroke = stroked(parsed.root());
        Ok(Self {
            tree: parsed,
            stroke,
        })
    }
    pub fn preview(&self, s: &Sight) -> Result<iced::widget::image::Handle> {
        // Iced applies opacity when compositing the preview.
        Ok(handle(&self.paint(s, 100)?))
    }
    fn paint(&self, s: &Sight, alpha: u8) -> Result<Pixmap> {
        let pad = s.outline as u32;
        let n = u32::from(s.size) + 2 * pad;
        let mut pm = raster(&self.tree, n, n, pad)?;
        let [r, g, b] = rgb(&s.color)?;
        let [br, bg, bb] = rgb(&s.border)?;
        let edges = outline_alpha(&pm, pad as usize);
        for (pixel, edge) in pm.pixels_mut().iter_mut().zip(edges) {
            if edge == 0 {
                continue;
            }
            let a = pixel.alpha();
            let mix = |fg: u8, bg: u8| {
                ((fg as u32 * a as u32 + bg as u32 * (edge - a) as u32) / edge as u32) as u8
            };
            let [r, g, b] = if s.original {
                let p = pixel.demultiply();
                [p.red(), p.green(), p.blue()]
            } else {
                [r, g, b]
            };
            *pixel = ColorU8::from_rgba(
                mix(r, br),
                mix(g, bg),
                mix(b, bb),
                (edge as u16 * alpha as u16 / 100) as u8,
            )
            .premultiply();
        }
        Ok(pm)
    }
}

pub fn render(s: &Sight) -> Result<(Pixmap, bool)> {
    let shape = Shape::parse(s)?;
    Ok((shape.paint(s, s.alpha)?, shape.stroke))
}

// Dilate only the silhouette. An interior pixel cannot increase the maximum
// anywhere: a neighbour of equal or higher alpha is closer to every other point.
fn outline_alpha(pm: &Pixmap, radius: usize) -> Vec<u8> {
    let w = pm.width() as usize;
    let h = pm.height() as usize;
    let pixels = pm.pixels();
    let mut mask: Vec<u8> = pixels.iter().map(|p| p.alpha()).collect();
    if radius == 0 {
        return mask;
    }
    let spans: Vec<_> = (0..=radius)
        .map(|d| (radius * radius - d * d).isqrt())
        .collect();
    for (i, p) in pixels.iter().enumerate() {
        let a = p.alpha();
        if a == 0 {
            continue;
        }
        let x = i % w;
        let y = i / w;
        if x > 0
            && x + 1 < w
            && y > 0
            && y + 1 < h
            && [i - 1, i + 1, i - w, i + w]
                .iter()
                .all(|&j| pixels[j].alpha() >= a)
        {
            continue;
        }
        for row in y.saturating_sub(radius)..=(y + radius).min(h - 1) {
            let span = spans[row.abs_diff(y)];
            let from = row * w + x.saturating_sub(span);
            let end = row * w + (x + span + 1).min(w);
            for v in &mut mask[from..end] {
                *v = (*v).max(a);
            }
        }
    }
    mask
}
pub fn handle(pm: &Pixmap) -> iced::widget::image::Handle {
    let rgba: Vec<_> = pm
        .pixels()
        .iter()
        .flat_map(|p| {
            let v = p.demultiply();
            [v.red(), v.green(), v.blue(), v.alpha()]
        })
        .collect();
    iced::widget::image::Handle::from_rgba(pm.width(), pm.height(), rgba)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outline_matches_full_disk_search() {
        let mut pm = Pixmap::new(27, 21).unwrap();
        let (w, h) = (pm.width() as usize, pm.height() as usize);
        for (i, p) in pm.pixels_mut().iter_mut().enumerate() {
            let a = if i % w < 10 {
                255
            } else {
                (i.wrapping_mul(71) % 256) as u8
            };
            *p = ColorU8::from_rgba(80, 120, 10, a).premultiply();
        }
        for radius in 0..=6 {
            let fast = outline_alpha(&pm, radius);
            for y in 0..h {
                for x in 0..w {
                    let mut expected = 0;
                    for j in y.saturating_sub(radius)..=(y + radius).min(h - 1) {
                        for i in x.saturating_sub(radius)..=(x + radius).min(w - 1) {
                            if x.abs_diff(i).pow(2) + y.abs_diff(j).pow(2) <= radius * radius {
                                expected = expected.max(pm.pixels()[j * w + i].alpha());
                            }
                        }
                    }
                    assert_eq!(fast[y * w + x], expected, "radius={radius} x={x} y={y}");
                }
            }
        }
    }

    #[test]
    fn shapes() {
        for i in 0..FORMS.len() {
            let s = Sight {
                shape: i,
                ..Default::default()
            };
            let (p, stroke) = render(&s).unwrap();
            assert!(p.pixels().iter().any(|p| p.alpha() > 0));
            assert_eq!(stroke, i != 0);
            let bigger = render(&Sight { stroke: 180, ..s }).unwrap().0;
            assert_eq!(p == bigger, i == 0);
        }
    }
    #[test]
    fn no_resources() {
        assert!(validate("<svg><image href='file:///abc'/></svg>").is_err());
    }
}
