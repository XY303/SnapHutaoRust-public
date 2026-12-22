use super::*;
use image::Frame;
use std::path::Path;
type Key = (String, u32);
#[derive(Default)]
pub struct Frames {
    current: HashSet<Key>,
    visible: HashSet<Key>,
}
impl Frames {
    fn rotate(&mut self) -> Vec<Key> {
        let expired = self.visible.difference(&self.current).cloned().collect();
        std::mem::swap(&mut self.current, &mut self.visible);
        self.current.clear();
        expired
    }
}
pub struct Library(pub Arc<Services>, pub bool, pub Frames);
/// GPUI caches completed assets until explicitly removed. Only keep artwork used
/// by the current scene. The on-disk cache is independent of the GPU atlas.
pub fn finish_frame(w: &mut Window, cx: &mut App) {
    let expired = cx.global_mut::<Library>().2.rotate();
    for key in expired {
        if let Some(Some(old)) = cx.fetch_asset::<Artwork>(&key) {
            let _ = w.drop_image(old);
        }
        cx.remove_asset::<Artwork>(&key);
    }
}
pub fn artwork(key: Key, w: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
    if key.0.is_empty() || cx.global::<Library>().1 {
        return None;
    }
    cx.global_mut::<Library>().2.current.insert(key.clone());
    w.use_asset::<Artwork>(&key, cx).flatten()
}
struct Cancel(tokio::task::AbortHandle);
impl Drop for Cancel {
    fn drop(&mut self) {
        self.0.abort()
    }
}

impl Global for Library {}

/// The key includes the decode size. Full-size game art is never retained for a 24-pixel badge.
pub struct Artwork;
impl Asset for Artwork {
    type Source = (String, u32);
    type Output = Option<Arc<RenderImage>>;
    fn load(
        (url, edge): Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let Library(api, offline, _) = cx.global::<Library>();
        let api = api.clone();
        let offline = *offline;
        let task = tokio::spawn(async move {
            if offline || url.is_empty() {
                return None;
            }
            static LIMIT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(5);
            let _permit = LIMIT.acquire().await.ok()?;
            let path = api.ctx.image_cache().get_path(&url).await.ok()?;
            tokio::task::spawn_blocking(move || decode(&path, edge, false))
                .await
                .ok()
                .flatten()
        });
        let guard = Cancel(task.abort_handle());
        async move {
            let _guard = guard;
            task.await.ok().flatten()
        }
    }
}
pub fn decode(path: &Path, edge: u32, blur: bool) -> Option<Arc<RenderImage>> {
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut source = reader.decode().ok()?;
    if source.width().max(source.height()) > edge {
        source = source.thumbnail(edge, edge)
    }
    if blur {
        source = source.blur(6.)
    }
    Some(frame(source.into_rgba8()))
}
pub fn frame(mut pixels: image::RgbaImage) -> Arc<RenderImage> {
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2)
    }
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}
pub fn remote(url: &str, n: f32, w: &mut Window, cx: &mut App) -> Div {
    let mut item = center().size(px(n)).flex_none().overflow_hidden();
    if !url.is_empty()
        && let Some(frame) = artwork((url.to_owned(), (n * 2.).ceil() as u32), w, cx)
    {
        item = item.child(picture(frame, n));
    }
    item
}
/// Sample at most 48 × 27 points from the decoded BGRA image, grouping hues into
/// the same fifteen-degree buckets as the launcher.
pub fn accent(image: &RenderImage) -> Option<Hsla> {
    let bytes = image.as_bytes(0)?;
    let mut bins = [(0f32, 0f32, 0f32); 24];
    let step = (bytes.len() / 4 / 1296).max(1);
    for pixel in bytes.as_chunks::<4>().0.iter().step_by(step).take(1296) {
        if pixel[3] < 200 {
            continue;
        }
        let c = Hsla::from(rgb(u32::from_be_bytes([0, pixel[2], pixel[1], pixel[0]])));
        if !(0.14..=0.88).contains(&c.l) || c.s < 0.16 {
            continue;
        }
        let weight = c.s * (1. - (c.l - 0.52).abs() * 1.35);
        let bin = &mut bins[((c.h * 24.) as usize).min(23)];
        bin.0 += weight;
        bin.1 += weight * c.h;
        bin.2 += weight * c.s;
    }
    let (weight, h, s) = bins.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    (weight > 0.).then(|| hsla(h / weight, s / weight, 0.56, 1.))
}
fn contrast(a: Hsla, b: Hsla) -> f32 {
    let luminance = |c: Hsla| {
        let c = c.to_rgb();
        let linear = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    };
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
impl Paint {
    pub fn sampled(light: bool, source: Option<Hsla>) -> Self {
        let mut p = Self::new(light);
        if let Some(mut color) = source {
            color.l = if light { 0.52 } else { 0.56 };
            color.s = if light {
                color.s.clamp(0.46, 0.72)
            } else {
                color.s.clamp(0.5, 0.8)
            };
            p.accent = color;
            let ink = Hsla::from(rgb(0x0e1720));
            p.on_accent = if contrast(color, ink) > contrast(color, white()) {
                ink
            } else {
                white()
            };
            p.tint = color.opacity(if light { 0.13 } else { 0.18 });
            p.outline = color.opacity(if light { 0.34 } else { 0.48 });
            let surface = Hsla::from(rgb(if light { 0xf8faff } else { 0x141824 }));
            for _ in 0..60 {
                if contrast(color, surface).min(contrast(color, p.bg)) >= 4.5 {
                    break;
                }
                color.l = (color.l + if light { -0.01 } else { 0.01 }).clamp(0., 1.);
            }
            p.accent_text = color;
        }
        p
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn switching_scenes_drops_previous_art_only() {
        let mut frames = Frames::default();
        let a = ("avatar".into(), 960);
        let b = ("icon".into(), 50);
        frames.current.extend([a.clone(), b.clone()]);
        assert!(frames.rotate().is_empty());
        frames.current.insert(b.clone());
        assert_eq!(frames.rotate(), vec![a]);
        assert_eq!(frames.rotate(), vec![b]);
        assert!(frames.rotate().is_empty());
    }
    #[::core::prelude::v1::test]
    fn sampled_colors_keep_legible_text() {
        for light in [false, true] {
            for hue in 0..24 {
                let p = Paint::sampled(light, Some(hsla(hue as f32 / 24., 0.86, 0.26, 1.)));
                assert!(contrast(p.accent_text, p.bg) >= 4.5);
                assert!(contrast(p.accent, p.on_accent) >= 4.);
            }
        }
    }
    #[::core::prelude::v1::test]
    fn sampling_respects_bgra_and_alpha() {
        let img = image::RgbaImage::from_pixel(48, 27, image::Rgba([220, 40, 40, 255]));
        assert!(accent(&frame(img)).unwrap().h < 0.02);
        let img = image::RgbaImage::from_pixel(48, 27, image::Rgba([220, 40, 40, 0]));
        assert!(accent(&frame(img)).is_none());
    }
}
