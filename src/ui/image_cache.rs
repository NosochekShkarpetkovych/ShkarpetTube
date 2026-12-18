//! Thumbnail/avatar memory: a bounded image cache.
//!
//! gpui keeps every image it has ever decoded unless an image cache is given, so
//! browsing for a while grows memory without limit. This cache keeps recently
//! shown images and frees the rest whenever the user moves to another page, and
//! while one long page is scrolled, the images that went off screen.
//! Pending requests and failed/unfinished entries are bounded too.
use gpui_kit::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use futures::channel::oneshot;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

/// Web images are decoded to at most this many pixels (854x480), keeping their
/// shape: cards get 1280x720 thumbnails but draw them about 350 px wide, so
/// decoding them whole took 3.7 MB each (and as much again on the GPU). Wide
/// channel banners still come out about 1570 px wide.
const MAX_PIXELS: u64 = 854 * 480;

type LoadResult = Result<Arc<RenderImage>, ImageCacheError>;

enum Own {
    Loading(HashSet<EntityId>),
    Done(LoadResult),
}

enum Slot {
    /// app assets (logo SVGs and such): gpui's own loader
    Gpui(ImageCacheItem),
    /// web images: fetched and downscaled here
    Web { state: Rc<RefCell<Own>>, _task: Task<()> },
}

impl Slot {
    fn get(&self) -> Option<LoadResult> {
        match self {
            Slot::Gpui(i) => i.get(),
            Slot::Web { state, .. } => match &*state.borrow() {
                Own::Done(r) => Some(r.clone()),
                Own::Loading(_) => None,
            },
        }
    }

    fn use_image(&self, window: &Window) -> Option<LoadResult> {
        match self {
            Slot::Gpui(i) => i.use_image(window),
            Slot::Web { state, .. } => match &mut *state.borrow_mut() {
                Own::Done(r) => Some(r.clone()),
                Own::Loading(views) => {
                    views.insert(window.current_view());
                    None
                }
            },
        }
    }

    fn new(resource: &Resource, cx: &mut App) -> Self {
        let url = match resource {
            Resource::Uri(u) if u.starts_with("http") => u.to_string(),
            _ => return Slot::Gpui(ImageCacheItem::new(resource, cx)),
        };
        let state = Rc::new(RefCell::new(Own::Loading(HashSet::default())));
        let weak = Rc::downgrade(&state);
        let task = cx.spawn(async move |cx| {
            let result = fetch_in_background(url).await.map_err(|e| ImageCacheError::Other(Arc::new(e)));
            let Some(state) = weak.upgrade() else { return };
            let prev = std::mem::replace(&mut *state.borrow_mut(), Own::Done(result));
            if let Own::Loading(views) = prev {
                cx.update(|cx| {
                    for v in views {
                        cx.notify(v);
                    }
                });
            }
        });
        Slot::Web { state, _task: task }
    }
}

type ImageRequest = (String, oneshot::Sender<anyhow::Result<Arc<RenderImage>>>);

/// Eight workers may be busy at once; keep at most this many requests waiting.
const IMAGE_WORKERS: usize = 8;
const PENDING_IMAGE_LOADS: usize = 64;

/// Keep blocking HTTP off GPUI's workers and bound both active and queued downloads.
async fn fetch_in_background(url: String) -> anyhow::Result<Arc<RenderImage>> {
    static QUEUE: OnceLock<mpsc::SyncSender<ImageRequest>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel::<ImageRequest>(PENDING_IMAGE_LOADS);
        let receiver = Arc::new(Mutex::new(receiver));
        for _ in 0..IMAGE_WORKERS {
            let receiver = receiver.clone();
            std::thread::spawn(move || loop {
                let job = receiver.lock().unwrap().recv();
                let Ok((url, result)) = job else { break };
                if !result.is_canceled() {
                    let _ = result.send(fetch_decode(&url));
                }
            });
        }
        sender
    });
    let (send, receive) = oneshot::channel();
    queue.try_send((url, send)).map_err(|error| match error {
        mpsc::TrySendError::Full(_) => anyhow::anyhow!("image load queue is full"),
        mpsc::TrySendError::Disconnected(_) => anyhow::anyhow!("image workers unavailable"),
    })?;
    receive.await?
}

/// Downloads an image and decodes it (BGRA, like gpui), shrinking oversized ones.
fn fetch_decode(url: &str) -> anyhow::Result<Arc<RenderImage>> {
    let bytes = crate::api::http::get_bytes(url, &[])?;
    if let Some(frames) = animated(&bytes) {
        return Ok(Arc::new(RenderImage::new(frames)));
    }
    let img = image::load_from_memory(&bytes)?;
    let (w, h) = (img.width(), img.height());
    let mut rgba = if w as u64 * h as u64 > MAX_PIXELS {
        let k = (MAX_PIXELS as f64 / (w as f64 * h as f64)).sqrt() as f32;
        let (nw, nh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
        image::imageops::resize(&img.into_rgba8(), nw, nh, image::imageops::FilterType::Triangle)
    } else {
        img.into_rgba8()
    };
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(rgba)])))
}

/// Animated images are kept this small (they're drawn at most 240px wide), cut
/// off after this many frames, and shrunk further to fit a memory budget, so one
/// GIF can't take much memory.
const ANIM_MAX: u32 = 240;
const ANIM_FRAMES: usize = 150;
const ANIM_BUDGET: f32 = 6.0 * 1024.0 * 1024.0;

/// Every frame of an animated GIF or WebP (BGRA, scaled down), or None for a still image.
fn animated(bytes: &[u8]) -> Option<smallvec::SmallVec<[image::Frame; 1]>> {
    use image::AnimationDecoder;
    use std::io::Cursor;
    let frames: Vec<image::Frame> = match image::guess_format(bytes).ok()? {
        image::ImageFormat::Gif => image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).ok()?.into_frames().take(ANIM_FRAMES).collect::<Result<_, _>>().ok()?,
        image::ImageFormat::WebP => {
            let d = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).ok()?;
            if !d.has_animation() {
                return None;
            }
            d.into_frames().take(ANIM_FRAMES).collect::<Result<_, _>>().ok()?
        }
        _ => return None,
    };
    if frames.len() < 2 {
        return None;
    }
    // long animations keep every other frame, each shown twice as long
    let step = if frames.len() > 40 { 2 } else { 1 };
    let count = frames.len().div_ceil(step);
    let (fw, fh) = frames[0].buffer().dimensions();
    let fit = (ANIM_BUDGET / (count as f32 * 4.0 * fw.max(1) as f32 * fh.max(1) as f32)).sqrt();
    let k = (ANIM_MAX as f32 / fw.max(1) as f32).min(ANIM_MAX as f32 / fh.max(1) as f32).min(fit).min(1.0);
    Some(
        frames
            .into_iter()
            .step_by(step)
            .map(|f| {
                // a frame time of 0-10 ms means "default" in GIFs; browsers show those for 100 ms
                let (n, d) = f.delay().numer_denom_ms();
                let (n, d) = if d == 0 || n as f32 / (d as f32) <= 10.0 { (100, 1) } else { (n, d) };
                let delay = image::Delay::from_numer_denom_ms(n * step as u32, d);
                let buf = f.into_buffer();
                let (w, h) = buf.dimensions();
                let mut buf = if k < 1.0 {
                    image::imageops::resize(&buf, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), image::imageops::FilterType::Triangle)
                } else {
                    buf
                };
                for px in buf.chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                image::Frame::from_parts(buf, 0, 0, delay)
            })
            .collect(),
    )
}

/// Decoded images above this are freed, least recently shown first.
const BUDGET_BYTES: usize = 48 * 1024 * 1024;
/// Count loading and failed entries too: they have no decoded-byte cost yet.
const MAX_CACHE_ENTRIES: usize = 256;
const FAILED_IMAGE_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(10);

fn cache_over_limit(total_bytes: usize, entry_count: usize) -> bool {
    total_bytes > BUDGET_BYTES || entry_count > MAX_CACHE_ENTRIES
}

fn cache_trimmed(total_bytes: usize, entry_count: usize) -> bool {
    total_bytes <= BUDGET_BYTES * 3 / 4 && entry_count <= MAX_CACHE_ENTRIES
}

/// Choose the least recently used image (older page first, then oldest draw).
fn lru_victim(entries: impl IntoIterator<Item = (u64, u64, u64)>) -> Option<u64> {
    entries
        .into_iter()
        .min_by_key(|(_, generation, tick)| (*generation, *tick))
        .map(|(key, _, _)| key)
}

/// On the current page, an image not drawn for this long is considered off screen.
const OFF_SCREEN_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

struct Entry {
    item: Slot,
    /// navigation generation in which it was last drawn
    used_gen: u64,
    /// render counter when it was last drawn (orders entries of the same generation)
    used_tick: u64,
    /// when it was last drawn
    used_at: std::time::Instant,
    bytes: usize,
    /// Failed requests are retried after a short cooldown instead of being cached forever.
    retry_after: Option<std::time::Instant>,
}

pub struct LruImageCache {
    items: HashMap<u64, Entry>,
    gen_: u64,
    tick: u64,
    /// sum of `bytes` over `items`
    total: usize,
    /// a trim of the current page is scheduled
    trim_pending: bool,
}

#[derive(Clone)]
pub struct Images(pub Entity<LruImageCache>);
impl Global for Images {}

pub fn init(cx: &mut App) -> Entity<LruImageCache> {
    let e = cx.new(|_| LruImageCache { items: HashMap::new(), gen_: 0, tick: 0, total: 0, trim_pending: false });
    cx.set_global(Images(e.clone()));
    // STREAMTUBE_IMAGE_STATS=<file>: write what the cache holds every few seconds (diagnostics)
    if let Some(path) = std::env::var_os("STREAMTUBE_IMAGE_STATS") {
        let e2 = e.clone();
        cx.spawn(async move |cx| loop {
            cx.background_executor().timer(std::time::Duration::from_secs(4)).await;
            let line = cx.update(|cx| {
                let c = e2.read(cx);
                let mut sizes: Vec<(usize, String)> = c
                    .items
                    .values()
                    .filter_map(|e| e.item.get().and_then(|r| r.ok()).map(|i| (size_of(&i), format!("{:?}", i.size(0)))))
                    .collect();
                sizes.sort_by(|a, b| b.0.cmp(&a.0));
                let total: usize = sizes.iter().map(|s| s.0).sum();
                format!("images={} decoded={}MB largest={:?}
", sizes.len(), total / 1048576, sizes.iter().take(5).map(|s| &s.1).collect::<Vec<_>>())
            });
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                let _ = f.write_all(line.as_bytes());
            }
        })
        .detach();
    }
    e
}

fn key(r: &Resource) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    r.hash(&mut h);
    h.finish()
}

fn size_of(img: &Arc<RenderImage>) -> usize {
    let s = img.size(0);
    (s.width.0.max(0) as usize) * (s.height.0.max(0) as usize) * 4 * img.frame_count().max(1)
}

impl ImageCache for LruImageCache {
    fn load(&mut self, resource: &Resource, window: &mut Window, cx: &mut App) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        self.tick += 1;
        let (g, t, now) = (self.gen_, self.tick, std::time::Instant::now());
        let resource_key = key(resource);
        // Enforce the entry bound synchronously. The delayed byte-budget trim
        // below is intentionally not responsible for limiting growth during a fast scroll.
        if !self.items.contains_key(&resource_key) {
            while self.items.len() >= MAX_CACHE_ENTRIES {
                if !self.evict_lru(cx) {
                    return None;
                }
            }
        }
        if self.items.get(&resource_key).is_some_and(|entry| {
            entry.retry_after.is_some_and(|retry_at| now >= retry_at)
        }) {
            self.items.remove(&resource_key);
        }
        let e = self.items.entry(resource_key).or_insert_with(|| Entry {
            item: Slot::new(resource, cx),
            used_gen: g,
            used_tick: t,
            used_at: now,
            bytes: 0,
            retry_after: None,
        });
        e.used_gen = g;
        e.used_tick = t;
        e.used_at = now;
        let r = e.item.use_image(window);
        if e.bytes == 0 {
            if let Some(Ok(img)) = &r {
                e.bytes = size_of(img);
                self.total += e.bytes;
            }
        }
        if matches!(&r, Some(Err(_))) {
            e.retry_after.get_or_insert(now + FAILED_IMAGE_RETRY_AFTER);
        }
        // Scrolling a long page draws new images without navigating, so nothing
        // else would bring the cache back within budget: free what went off screen
        // shortly after (once the scroll has settled into a frame).
        if cache_over_limit(self.total, self.items.len()) && !self.trim_pending {
            if let Some(images) = cx.try_global::<Images>().map(|i| i.0.clone()) {
                self.trim_pending = true;
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(std::time::Duration::from_millis(1200)).await;
                    let _ = cx.update(|cx| {
                        let freed = images.update(cx, |c, cx| {
                            c.trim_pending = false;
                            c.trim_off_screen(cx)
                        });
                        // a view that wasn't redrawn may still show a freed picture
                        if freed {
                            crate::ui::app::refresh_all_pages(cx);
                        }
                    });
                })
                .detach();
            }
        }
        r
    }
}

impl LruImageCache {
    /// Evicts one least-recently-used entry so insertion can never exceed the hard cap.
    fn evict_lru(&mut self, cx: &mut App) -> bool {
        let Some(victim) = lru_victim(
            self.items.iter().map(|(key, entry)| (*key, entry.used_gen, entry.used_tick)),
        ) else {
            return false;
        };
        if let Some(entry) = self.items.remove(&victim) {
            self.total = self.total.saturating_sub(entry.bytes);
            if let Some(Ok(img)) = entry.item.get() {
                cx.drop_image(img, None);
            }
            true
        } else {
            false
        }
    }

    /// Frees images not drawn on the current page until the cache is within budget.
    fn trim(&mut self, cx: &mut App) -> bool {
        let gen_ = self.gen_;
        self.trim_where(|e| e.used_gen < gen_, cx)
    }

    /// Like `trim`, and also frees images of the current page that have not been
    /// drawn for at least `OFF_SCREEN_AFTER`.
    fn trim_off_screen(&mut self, cx: &mut App) -> bool {
        let now = std::time::Instant::now();
        let gen_ = self.gen_;
        self.trim_where(|e| e.used_gen < gen_ || e.used_at + OFF_SCREEN_AFTER < now, cx)
    }

    /// Frees eligible images, least recently shown first, until both the byte
    /// budget and the entry-count limit have comfortable headroom.
    fn trim_where(&mut self, may_free: impl Fn(&Entry) -> bool, cx: &mut App) -> bool {
        if !cache_over_limit(self.total, self.items.len()) {
            return false;
        }
        let mut old: Vec<(u64, u64, u64)> = self.items.iter().filter(|(_, e)| may_free(e)).map(|(k, e)| (e.used_gen, e.used_tick, *k)).collect();
        old.sort_unstable();
        let mut freed = false;
        for (_, _, k) in old {
            if cache_trimmed(self.total, self.items.len()) {
                break;
            }
            if let Some(e) = self.items.remove(&k) {
                self.total = self.total.saturating_sub(e.bytes);
                if let Some(Ok(img)) = e.item.get() {
                    cx.drop_image(img, None);
                }
                freed = true;
            }
        }
        freed
    }
}

/// Called when the user navigates: images drawn from now on belong to the new page.
/// A moment later (once the new page has drawn), images over budget are freed and
/// the pages kept for Back/Forward are told to redraw, so they reload what they need.
pub fn on_navigate(cx: &mut App) {
    let Some(images) = cx.try_global::<Images>().map(|i| i.0.clone()) else { return };
    images.update(cx, |c, _| c.gen_ += 1);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(1500)).await;
        let _ = cx.update(|cx| {
            let freed = images.update(cx, |c, cx| c.trim(cx));
            if freed {
                crate::ui::app::refresh_all_pages(cx);
            }
        });
    })
    .detach();
}


#[cfg(test)]
mod memory_bound_tests {
    use super::{cache_over_limit, cache_trimmed, lru_victim, BUDGET_BYTES, MAX_CACHE_ENTRIES};

    #[test]
    fn pending_and_failed_entries_count_toward_the_cache_limit() {
        assert!(!cache_over_limit(0, MAX_CACHE_ENTRIES));
        assert!(cache_over_limit(0, MAX_CACHE_ENTRIES + 1));
    }

    #[test]
    fn decoded_bytes_and_entry_count_are_both_required_to_be_trimmed() {
        assert!(cache_over_limit(BUDGET_BYTES + 1, 0));
        assert!(cache_trimmed(BUDGET_BYTES * 3 / 4, MAX_CACHE_ENTRIES));
        assert!(!cache_trimmed(BUDGET_BYTES * 3 / 4, MAX_CACHE_ENTRIES + 1));
    }

    #[test]
    fn lru_eviction_prefers_previous_pages_then_oldest_current_page_entry() {
        assert_eq!(
            lru_victim([(10, 0, 99), (20, 1, 1), (30, 1, 2)]),
            Some(10)
        );
        assert_eq!(
            lru_victim([(20, 1, 8), (30, 1, 2), (40, 1, 5)]),
            Some(30)
        );
    }
}
