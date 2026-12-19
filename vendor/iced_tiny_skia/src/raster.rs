use crate::core::image as raster;
use crate::core::{Rectangle, Size};
use crate::graphics;

use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::collections::hash_map;

#[derive(Debug)]
pub struct Pipeline {
    cache: RefCell<Cache>,
    backdrop: Option<Backdrop>,
}

// Keep one opaque background across tab switches. Only the visible
// rectangle is cached, with the original sampling and DPI transform.
#[derive(Debug)]
struct Backdrop {
    id: raster::Id,
    bounds: Rectangle,
    transform: tiny_skia::Transform,
    filter: raster::FilterMethod,
    source: Size<u32>,
    area: tiny_skia::IntRect,
    pixels: tiny_skia::Pixmap,
}

impl Backdrop {
    fn copy(
        &self,
        dst: &mut tiny_skia::PixmapMut<'_>,
        area: tiny_skia::IntRect,
    ) {
        let x = area.x() as usize;
        let y = area.y() as usize;
        let w = area.width() as usize;
        let stride = dst.width() as usize;
        let src_stride = self.pixels.width() as usize;
        let start = (y - self.area.y() as usize) * src_stride + x
            - self.area.x() as usize;
        for i in 0..area.height() as usize {
            let a = (y + i) * stride + x;
            let b = start + i * src_stride;
            dst.pixels_mut()[a..a + w]
                .copy_from_slice(&self.pixels.pixels()[b..b + w]);
        }
    }
}

impl Pipeline {
    pub fn new() -> Self {
        Self {
            cache: RefCell::new(Cache::default()),
            backdrop: None,
        }
    }

    pub fn load(
        &self,
        handle: &raster::Handle,
    ) -> Result<raster::Allocation, raster::Error> {
        let mut cache = self.cache.borrow_mut();
        let image = cache.allocate(handle)?;

        #[allow(unsafe_code)]
        Ok(unsafe {
            raster::allocate(handle, Size::new(image.width(), image.height()))
        })
    }

    pub fn dimensions(&self, handle: &raster::Handle) -> Option<Size<u32>> {
        if let Some(bg) = &self.backdrop {
            if bg.id == handle.id() {
                return Some(bg.source);
            }
        }
        let mut cache = self.cache.borrow_mut();
        let image = cache.allocate(handle).ok()?;

        Some(Size::new(image.width(), image.height()))
    }

    pub fn draw(
        &mut self,
        handle: &raster::Handle,
        filter_method: raster::FilterMethod,
        bounds: Rectangle,
        opacity: f32,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        transform: tiny_skia::Transform,
        clip_mask: Option<&tiny_skia::Mask>,
        clip: Rectangle,
    ) {
        // Match adjust_clip_mask's integer scanlines. The fast path is
        // restricted to axis-aligned images and rectangular layer clips.
        let area = tiny_skia::IntRect::from_ltrb(
            (clip.x.round() as i32).max(0),
            (clip.y.round() as i32).max(0),
            ((clip.x + clip.width).round() as i32).min(pixels.width() as i32),
            ((clip.y + clip.height).round() as i32).min(pixels.height() as i32),
        );
        let eligible = opacity == 1.0
            && clip_mask.is_some()
            && bounds.width >= 512.0
            && bounds.height >= 256.0
            && transform.kx == 0.0
            && transform.ky == 0.0;
        if let (true, Some(bg), Some(rect)) = (eligible, &self.backdrop, area) {
            if bg.id == handle.id()
                && bg.bounds == bounds
                && bg.transform == transform
                && bg.filter == filter_method
                && bg.area.intersect(&rect) == Some(rect)
            {
                bg.copy(pixels, rect);
                return;
            }
        }
        let mut cache = self.cache.borrow_mut();

        let Ok(image) = cache.allocate(handle) else {
            return;
        };

        let width_scale = bounds.width / image.width() as f32;
        let height_scale = bounds.height / image.height() as f32;

        let scaled = transform.pre_scale(width_scale, height_scale);

        let quality = match filter_method {
            raster::FilterMethod::Linear => tiny_skia::FilterQuality::Bilinear,
            raster::FilterMethod::Nearest => tiny_skia::FilterQuality::Nearest,
        };

        let paint = tiny_skia::PixmapPaint {
            quality,
            opacity,
            ..Default::default()
        };
        let x = (bounds.x / width_scale) as i32;
        let y = (bounds.y / height_scale) as i32;
        if let Some(rect) = area.filter(|r| {
            eligible
                && (65_536..=4_194_304)
                    .contains(&r.width().saturating_mul(r.height()))
        }) {
            if let Some(mut bitmap) =
                tiny_skia::Pixmap::new(rect.width(), rect.height())
            {
                bitmap.draw_pixmap(
                    x,
                    y,
                    image,
                    &paint,
                    scaled.post_translate(-rect.x() as f32, -rect.y() as f32),
                    None,
                );
                if bitmap.pixels().iter().all(|p| p.alpha() == 255) {
                    let bg = Backdrop {
                        id: handle.id(),
                        bounds,
                        transform,
                        filter: filter_method,
                        source: Size::new(image.width(), image.height()),
                        area: rect,
                        pixels: bitmap,
                    };
                    bg.copy(pixels, rect);
                    self.backdrop = Some(bg);
                    return;
                }
            }
        }
        pixels.draw_pixmap(x, y, image, &paint, scaled, clip_mask);
    }

    pub fn trim_cache(&mut self) {
        self.cache.borrow_mut().trim();
    }
}

#[derive(Debug, Default)]
struct Cache {
    entries: FxHashMap<raster::Id, Option<Entry>>,
    hits: FxHashSet<raster::Id>,
}

impl Cache {
    pub fn allocate(
        &mut self,
        handle: &raster::Handle,
    ) -> Result<tiny_skia::PixmapRef<'_>, raster::Error> {
        let id = handle.id();

        if let hash_map::Entry::Vacant(entry) = self.entries.entry(id) {
            let image = match graphics::image::load(handle) {
                Ok(image) => image,
                Err(error) => {
                    let _ = entry.insert(None);

                    return Err(error);
                }
            };

            if image.width() == 0 || image.height() == 0 {
                return Err(raster::Error::Empty);
            }

            let mut buffer =
                vec![0u32; image.width() as usize * image.height() as usize];

            for (i, pixel) in image.pixels().enumerate() {
                let [r, g, b, a] = pixel.0;

                buffer[i] = bytemuck::cast(
                    tiny_skia::ColorU8::from_rgba(b, g, r, a).premultiply(),
                );
            }

            let _ = entry.insert(Some(Entry {
                width: image.width(),
                height: image.height(),
                pixels: buffer,
            }));
        }

        let _ = self.hits.insert(id);

        Ok(self
            .entries
            .get(&id)
            .unwrap()
            .as_ref()
            .map(|entry| {
                tiny_skia::PixmapRef::from_bytes(
                    bytemuck::cast_slice(&entry.pixels),
                    entry.width,
                    entry.height,
                )
                .expect("Build pixmap from image bytes")
            })
            .expect("Image should be allocated"))
    }

    fn trim(&mut self) {
        self.entries.retain(|key, _| self.hits.contains(key));
        self.hits.clear();
    }
}

#[derive(Debug)]
struct Entry {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}
