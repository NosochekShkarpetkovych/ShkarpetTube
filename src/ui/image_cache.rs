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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};


/// Hidden, opt-in aggregate telemetry. It never stores URLs, account names or per-image keys.
static IMAGE_STATS_ENABLED: AtomicBool = AtomicBool::new(false);
static CACHE_HITS: AtomicU64 = AtomicU64::new(0);
static CACHE_MISSES: AtomicU64 = AtomicU64::new(0);
static INFLIGHT_REUSES: AtomicU64 = AtomicU64::new(0);
static FAILED_CACHE_REUSES: AtomicU64 = AtomicU64::new(0);
static IMAGE_RETRIES: AtomicU64 = AtomicU64::new(0);
static QUEUE_SUBMITTED: AtomicU64 = AtomicU64::new(0);
static QUEUE_FULL: AtomicU64 = AtomicU64::new(0);
static QUEUE_EVICTED: AtomicU64 = AtomicU64::new(0);
static QUEUE_RETRIES: AtomicU64 = AtomicU64::new(0);
static QUEUE_WAIT_COUNT: AtomicU64 = AtomicU64::new(0);
static QUEUE_WAIT_MS: AtomicU64 = AtomicU64::new(0);
static QUEUE_WAIT_MAX_MS: AtomicU64 = AtomicU64::new(0);
static NETWORK_COUNT: AtomicU64 = AtomicU64::new(0);
static NETWORK_MS: AtomicU64 = AtomicU64::new(0);
static NETWORK_MAX_MS: AtomicU64 = AtomicU64::new(0);
static DECODE_COUNT: AtomicU64 = AtomicU64::new(0);
static DECODE_MS: AtomicU64 = AtomicU64::new(0);
static DECODE_MAX_MS: AtomicU64 = AtomicU64::new(0);
static IMAGE_FAILURES: AtomicU64 = AtomicU64::new(0);

fn metric_inc(counter: &AtomicU64) {
    if IMAGE_STATS_ENABLED.load(Ordering::Relaxed) {
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

fn metric_duration(total: &AtomicU64, count: &AtomicU64, max: &AtomicU64, started: std::time::Instant) {
    if IMAGE_STATS_ENABLED.load(Ordering::Relaxed) {
        let elapsed = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
        total.fetch_add(elapsed, Ordering::Relaxed);
        count.fetch_add(1, Ordering::Relaxed);
        max.fetch_max(elapsed, Ordering::Relaxed);
    }
}

fn take_metric(counter: &AtomicU64) -> u64 {
    counter.swap(0, Ordering::Relaxed)
}

fn image_metric_summary() -> String {
    let queue_count = take_metric(&QUEUE_WAIT_COUNT);
    let network_count = take_metric(&NETWORK_COUNT);
    let decode_count = take_metric(&DECODE_COUNT);
    let queue_ms = take_metric(&QUEUE_WAIT_MS);
    let network_ms = take_metric(&NETWORK_MS);
    let decode_ms = take_metric(&DECODE_MS);
    let average = |sum: u64, count: u64| if count == 0 { 0 } else { sum / count };
    format!(
        "cache_hit={} cache_miss={} inflight_reuse={} failed_reuse={} retries={} queue_submitted={} queue_full={} queue_evicted={} queue_retry={} queue_wait_avg_ms={} queue_wait_max_ms={} network_avg_ms={} network_max_ms={} decode_avg_ms={} decode_max_ms={} failures={}",
        take_metric(&CACHE_HITS),
        take_metric(&CACHE_MISSES),
        take_metric(&INFLIGHT_REUSES),
        take_metric(&FAILED_CACHE_REUSES),
        take_metric(&IMAGE_RETRIES),
        take_metric(&QUEUE_SUBMITTED),
        take_metric(&QUEUE_FULL),
        take_metric(&QUEUE_EVICTED),
        take_metric(&QUEUE_RETRIES),
        average(queue_ms, queue_count),
        take_metric(&QUEUE_WAIT_MAX_MS),
        average(network_ms, network_count),
        take_metric(&NETWORK_MAX_MS),
        average(decode_ms, decode_count),
        take_metric(&DECODE_MAX_MS),
        take_metric(&IMAGE_FAILURES),
    )
}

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
    Web {
        state: Rc<RefCell<Own>>,
        priority: Arc<AtomicU64>,
        _task: Task<()>,
    },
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
            Slot::Web { state, priority, .. } => {
                // A redraw means this resource is being requested again now.
                // Promote it so visible images outrank stale queued work.
                priority.store(next_image_priority(), Ordering::Relaxed);
                match &mut *state.borrow_mut() {
                    Own::Done(r) => Some(r.clone()),
                    Own::Loading(views) => {
                        views.insert(window.current_view());
                        None
                    }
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
        let priority = Arc::new(AtomicU64::new(next_image_priority()));
        let request_priority = priority.clone();
        let task = cx.spawn(async move |cx| {
            // Queue pressure/eviction is transient. Do not turn it into a cached
            // image failure (which would hide a newly visible image for 10 sec).
            let result = loop {
                match fetch_in_background(url.clone(), request_priority.clone()).await {
                    Err(error) if is_image_queue_pressure(&error) => {
                        metric_inc(&QUEUE_RETRIES);
                        cx.background_executor().timer(IMAGE_QUEUE_RETRY_DELAY).await;
                    }
                    result => break result.map_err(|e| ImageCacheError::Other(Arc::new(e))),
                }
            };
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
        Slot::Web { state, priority, _task: task }
    }
}

struct ImageRequest {
    url: String,
    result: oneshot::Sender<anyhow::Result<Arc<RenderImage>>>,
    /// Updated whenever GPUI asks to draw this resource again.
    priority: Arc<AtomicU64>,
    queued_at: std::time::Instant,
}

/// Eight workers may be busy at once; keep at most this many requests waiting.
const IMAGE_WORKERS: usize = 8;
const PENDING_IMAGE_LOADS: usize = 64;
/// Queue pressure is temporary. Retry admission promptly without marking the image failed.
const IMAGE_QUEUE_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(50);
static IMAGE_PRIORITY_SEQUENCE: AtomicU64 = AtomicU64::new(1);

fn next_image_priority() -> u64 {
    IMAGE_PRIORITY_SEQUENCE.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug)]
enum ImageQueuePressure {
    Full,
    Evicted,
}

impl std::fmt::Display for ImageQueuePressure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Full => "image load queue is full",
            Self::Evicted => "image request was displaced by a higher-priority visible image",
        })
    }
}

impl std::error::Error for ImageQueuePressure {}

fn is_image_queue_pressure(error: &anyhow::Error) -> bool {
    error.downcast_ref::<ImageQueuePressure>().is_some()
}

fn highest_priority_index(requests: &[ImageRequest]) -> Option<usize> {
    requests
        .iter()
        .enumerate()
        .max_by_key(|(_, request)| request.priority.load(Ordering::Relaxed))
        .map(|(index, _)| index)
}

#[derive(Default)]
struct ImageWorkQueue {
    requests: Mutex<Vec<ImageRequest>>,
    ready: Condvar,
}

impl ImageWorkQueue {
    /// Admit a request, displacing the stalest queued request when a newer visible
    /// resource arrives. The displaced slot receives a transient error and retries.
    fn try_push(&self, request: ImageRequest) -> Result<(), ImageRequest> {
        let mut requests = self.requests.lock().unwrap();
        if requests.len() < PENDING_IMAGE_LOADS {
            requests.push(request);
            metric_inc(&QUEUE_SUBMITTED);
            self.ready.notify_one();
            return Ok(());
        }

        let Some(lowest_index) = requests
            .iter()
            .enumerate()
            .min_by_key(|(_, queued)| queued.priority.load(Ordering::Relaxed))
            .map(|(index, _)| index)
        else {
            return Err(request);
        };
        let incoming_priority = request.priority.load(Ordering::Relaxed);
        let lowest_priority = requests[lowest_index].priority.load(Ordering::Relaxed);
        if incoming_priority <= lowest_priority {
            return Err(request);
        }

        let displaced = requests.swap_remove(lowest_index);
        requests.push(request);
        metric_inc(&QUEUE_SUBMITTED);
        metric_inc(&QUEUE_EVICTED);
        drop(requests);
        let _ = displaced
            .result
            .send(Err(anyhow::Error::new(ImageQueuePressure::Evicted)));
        self.ready.notify_one();
        Ok(())
    }

    fn pop_next(&self) -> ImageRequest {
        let mut requests = self.requests.lock().unwrap();
        loop {
            if let Some(index) = highest_priority_index(&requests) {
                return requests.swap_remove(index);
            }
            requests = self.ready.wait(requests).unwrap();
        }
    }
}

/// Keep blocking HTTP off GPUI's workers and bound both active and queued downloads.
async fn fetch_in_background(
    url: String,
    priority: Arc<AtomicU64>,
) -> anyhow::Result<Arc<RenderImage>> {
    static QUEUE: OnceLock<Arc<ImageWorkQueue>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let queue = Arc::new(ImageWorkQueue::default());
        for _ in 0..IMAGE_WORKERS {
            let queue = queue.clone();
            std::thread::spawn(move || loop {
                let request = queue.pop_next();
                if !request.result.is_canceled() {
                    metric_duration(&QUEUE_WAIT_MS, &QUEUE_WAIT_COUNT, &QUEUE_WAIT_MAX_MS, request.queued_at);
                    let _ = request.result.send(fetch_decode(&request.url));
                }
            });
        }
        queue
    });

    let (send, receive) = oneshot::channel();
    if queue.try_push(ImageRequest { url, result: send, priority, queued_at: std::time::Instant::now() }).is_err() {
        metric_inc(&QUEUE_FULL);
        return Err(anyhow::Error::new(ImageQueuePressure::Full));
    }
    receive.await?
}

/// Hard limits for image responses and decoder allocations.
const MAX_IMAGE_DOWNLOAD_BYTES: usize = 8 * 1024 * 1024;
const MAX_DECODE_PIXELS: u64 = 4 * 1024 * 1024;
const DECODE_ALLOC_LIMIT: usize = 24 * 1024 * 1024;
const ANIM_DECODE_ALLOC_LIMIT: usize = 16 * 1024 * 1024;

fn decode_limits(max_alloc: usize) -> image::Limits {
    let mut limits = image::Limits::default();
    // Width/height are checked from decoder headers before pixel buffers are allocated.
    limits.max_alloc = Some(max_alloc as u64);
    limits
}

fn dimensions_within_decode_limit(width: u32, height: u32) -> bool {
    width > 0
        && height > 0
        && u64::from(width).saturating_mul(u64::from(height)) <= MAX_DECODE_PIXELS
}

/// Downloads an image and decodes it (BGRA, like gpui), shrinking oversized ones.
fn fetch_decode(url: &str) -> anyhow::Result<Arc<RenderImage>> {
    let network_started = std::time::Instant::now();
    let bytes_result = crate::api::http::get_bytes_limited(url, &[], MAX_IMAGE_DOWNLOAD_BYTES);
    metric_duration(&NETWORK_MS, &NETWORK_COUNT, &NETWORK_MAX_MS, network_started);
    let bytes = bytes_result?;

    let decode_started = std::time::Instant::now();
    let decoded = (|| -> anyhow::Result<Arc<RenderImage>> {
        if let Some(frames) = animated(&bytes) {
            return Ok(Arc::new(RenderImage::new(frames)));
        }

        // Inspect dimensions before decoding, then apply the decoder's allocation limit.
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes.as_slice()))
            .with_guessed_format()?;
        let format = reader
            .format()
            .ok_or_else(|| anyhow::anyhow!("unsupported image format"))?;
        reader.limits(decode_limits(DECODE_ALLOC_LIMIT));
        let (w, h) = reader.into_dimensions()?;
        if !dimensions_within_decode_limit(w, h) {
            anyhow::bail!("image dimensions exceed the decode limit");
        }

        let mut reader = image::ImageReader::with_format(
            std::io::Cursor::new(bytes.as_slice()),
            format,
        );
        reader.limits(decode_limits(DECODE_ALLOC_LIMIT));
        let img = reader.decode()?;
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
    })();
    metric_duration(&DECODE_MS, &DECODE_COUNT, &DECODE_MAX_MS, decode_started);
    if decoded.is_err() {
        metric_inc(&IMAGE_FAILURES);
    }
    decoded
}

/// Animated images are kept this small (they're drawn at most 240px wide), cut
/// off after this many frames, and shrunk further to fit a memory budget.
const ANIM_MAX: u32 = 240;
const ANIM_FRAMES: usize = 150;
const ANIM_BUDGET: f32 = 6.0 * 1024.0 * 1024.0;

/// Count a bounded number of frames without retaining the decoded image buffers.
fn animation_frame_count(
    frames: impl Iterator<Item = image::ImageResult<image::Frame>>,
) -> Option<usize> {
    let mut count = 0;
    for frame in frames.take(ANIM_FRAMES) {
        let _decoded_frame = frame.ok()?;
        count += 1;
    }
    (count >= 2).then_some(count)
}

/// Scale each frame as it is decoded; unscaled frames are never accumulated.
fn scaled_animation_frames(
    frames: impl Iterator<Item = image::ImageResult<image::Frame>>,
    count: usize,
) -> Option<smallvec::SmallVec<[image::Frame; 1]>> {
    let step = if count > 40 { 2 } else { 1 };
    let kept_count = count.div_ceil(step).max(1);
    let mut output = smallvec::SmallVec::new();

    for (index, frame) in frames.take(count).enumerate() {
        let frame = frame.ok()?;
        if index % step != 0 {
            continue;
        }
        // A frame time of 0-10 ms means "default" in GIFs; browsers show those for 100 ms.
        let (n, d) = frame.delay().numer_denom_ms();
        let (n, d) = if d == 0 || n as f32 / (d as f32) <= 10.0 { (100, 1) } else { (n, d) };
        let delay = image::Delay::from_numer_denom_ms(n * step as u32, d);

        let mut buffer = frame.into_buffer();
        let (width, height) = buffer.dimensions();
        let fit = (ANIM_BUDGET
            / (kept_count as f32 * 4.0 * width.max(1) as f32 * height.max(1) as f32))
            .sqrt();
        let scale = (ANIM_MAX as f32 / width.max(1) as f32)
            .min(ANIM_MAX as f32 / height.max(1) as f32)
            .min(fit)
            .min(1.0);
        if scale < 1.0 {
            buffer = image::imageops::resize(
                &buffer,
                ((width as f32 * scale) as u32).max(1),
                ((height as f32 * scale) as u32).max(1),
                image::imageops::FilterType::Triangle,
            );
        }
        for px in buffer.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        output.push(image::Frame::from_parts(buffer, 0, 0, delay));
    }

    (output.len() >= 2).then_some(output)
}

fn gif_decoder<'a>(
    bytes: &'a [u8],
) -> Option<image::codecs::gif::GifDecoder<std::io::Cursor<&'a [u8]>>> {
    use image::ImageDecoder;
    let mut decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions();
    if !dimensions_within_decode_limit(width, height) {
        return None;
    }
    decoder.set_limits(decode_limits(ANIM_DECODE_ALLOC_LIMIT)).ok()?;
    Some(decoder)
}

fn webp_decoder<'a>(
    bytes: &'a [u8],
) -> Option<image::codecs::webp::WebPDecoder<std::io::Cursor<&'a [u8]>>> {
    use image::ImageDecoder;
    let mut decoder = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    if !decoder.has_animation() {
        return None;
    }
    let (width, height) = decoder.dimensions();
    if !dimensions_within_decode_limit(width, height) {
        return None;
    }
    decoder.set_limits(decode_limits(ANIM_DECODE_ALLOC_LIMIT)).ok()?;
    Some(decoder)
}

/// Every frame of an animated GIF or WebP (BGRA, scaled down), or None for a still image.
fn animated(bytes: &[u8]) -> Option<smallvec::SmallVec<[image::Frame; 1]>> {
    use image::AnimationDecoder;
    match image::guess_format(bytes).ok()? {
        image::ImageFormat::Gif => {
            let count = animation_frame_count(gif_decoder(bytes)?.into_frames())?;
            scaled_animation_frames(gif_decoder(bytes)?.into_frames(), count)
        }
        image::ImageFormat::WebP => {
            let count = animation_frame_count(webp_decoder(bytes)?.into_frames())?;
            scaled_animation_frames(webp_decoder(bytes)?.into_frames(), count)
        }
        _ => None,
    }
}

#[cfg(test)]
mod animation_memory_tests {
    use super::{animation_frame_count, scaled_animation_frames, ANIM_FRAMES};

    fn tiny_frame() -> image::Frame {
        image::Frame::new(image::RgbaImage::from_pixel(1, 1, image::Rgba([10, 20, 30, 255])))
    }

    #[test]
    fn animation_probe_stops_at_the_frame_limit() {
        let frames = (0..ANIM_FRAMES + 5)
            .map(|_| Ok::<_, image::ImageError>(tiny_frame()));
        assert_eq!(animation_frame_count(frames), Some(ANIM_FRAMES));
    }

    #[test]
    fn long_animations_are_decimated_and_scaled_while_streaming() {
        let frames = (0..60)
            .map(|_| Ok::<_, image::ImageError>(image::Frame::new(
                image::RgbaImage::from_pixel(480, 270, image::Rgba([10, 20, 30, 255])),
            )));
        let scaled = scaled_animation_frames(frames, 60).unwrap();
        assert_eq!(scaled.len(), 30);
        assert!(scaled.iter().all(|frame| {
            let (w, h) = frame.buffer().dimensions();
            w <= 240 && h <= 240
        }));
        let retained_bytes: usize = scaled
            .iter()
            .map(|frame| (frame.buffer().width() * frame.buffer().height() * 4) as usize)
            .sum();
        assert!(retained_bytes <= 6 * 1024 * 1024);
    }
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

/// Keep a small, bounded warm set of channel avatars across page navigation.
/// Each is capped at 240 px by api::json::limit_avatar, so 64 entries fit well inside
/// the existing decoded-image budget without raising the global cache ceiling.
const MAX_CACHED_AVATAR_ENTRIES: usize = 64;

fn is_avatar_url(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .is_some_and(|host| matches!(host.as_str(), "yt3.ggpht.com" | "yt3.googleusercontent.com"))
}

/// Prefer evicting thumbnails before avatars, then preserve the existing page-age/LRU order.
fn lru_victim(entries: impl IntoIterator<Item = (u64, bool, u64, u64)>) -> Option<u64> {
    entries
        .into_iter()
        .min_by_key(|(_, is_avatar, generation, tick)| (*is_avatar, *generation, *tick))
        .map(|(key, _, _, _)| key)
}

fn lru_avatar_victim(entries: impl IntoIterator<Item = (u64, bool, u64, u64)>) -> Option<u64> {
    entries
        .into_iter()
        .filter(|(_, is_avatar, _, _)| *is_avatar)
        .min_by_key(|(_, _, generation, tick)| (*generation, *tick))
        .map(|(key, _, _, _)| key)
}

/// Keep the current page and two recently visited page generations warm when memory allows.
/// The global byte/entry ceilings still win under pressure; LRU eviction then removes
/// the oldest page first instead of flushing every previous page on each navigation.
const WARM_PAGE_GENERATIONS: u64 = 3;

fn oldest_warm_generation(current: u64) -> u64 {
    current.saturating_sub(WARM_PAGE_GENERATIONS - 1)
}

/// The OS may stop scheduling frames for an inactive window even while its contents
/// remain visible on another monitor. Do not use stale draw timestamps to evict those images.
static WINDOW_ACTIVE: AtomicBool = AtomicBool::new(true);

pub fn set_window_active(active: bool) {
    WINDOW_ACTIVE.store(active, Ordering::Relaxed);
}

fn should_trim_off_screen_entry(
    entry_generation: u64,
    current_generation: u64,
    was_recently_drawn: bool,
    window_active: bool,
) -> bool {
    entry_generation < oldest_warm_generation(current_generation)
        || (window_active && entry_generation == current_generation && !was_recently_drawn)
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
    /// Small channel avatars get a separate retention preference within the same hard limits.
    is_avatar: bool,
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
        IMAGE_STATS_ENABLED.store(true, Ordering::Relaxed);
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
                format!("images={} decoded={}MB largest={:?} {}
", sizes.len(), total / 1048576, sizes.iter().take(5).map(|s| &s.1).collect::<Vec<_>>(), image_metric_summary())
            });
            use std::io::Write;
            if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1_048_576) {
                let _ = std::fs::write(&path, b"");
            }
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
        let is_avatar = matches!(resource, Resource::Uri(url) if is_avatar_url(url.as_ref()));
        // Keep up to 64 recent channel avatars warm across page changes. They share
        // the same 256-entry / 48 MiB global ceilings; this only changes eviction order.
        if !self.items.contains_key(&resource_key) {
            if is_avatar {
                while self.items.values().filter(|entry| entry.is_avatar).count() >= MAX_CACHED_AVATAR_ENTRIES {
                    if !self.evict_lru_avatar(cx, Some(&mut *window)) {
                        break;
                    }
                }
            }
            // Enforce the global entry bound synchronously; never grow past it during a fast scroll.
            while self.items.len() >= MAX_CACHE_ENTRIES {
                if !self.evict_lru(cx, Some(&mut *window)) {
                    return None;
                }
            }
        }
        if self.items.get(&resource_key).is_some_and(|entry| {
            entry.retry_after.is_some_and(|retry_at| now >= retry_at)
        }) {
            self.items.remove(&resource_key);
            metric_inc(&IMAGE_RETRIES);
        }
        let tracked_web_image = matches!(resource, Resource::Uri(url) if url.starts_with("http"));
        if tracked_web_image {
            if let Some(existing) = self.items.get(&resource_key) {
                match existing.item.get() {
                    None => metric_inc(&INFLIGHT_REUSES),
                    Some(Ok(_)) => metric_inc(&CACHE_HITS),
                    Some(Err(_)) => metric_inc(&FAILED_CACHE_REUSES),
                }
            } else {
                metric_inc(&CACHE_MISSES);
            }
        }
        let e = self.items.entry(resource_key).or_insert_with(|| Entry {
            item: Slot::new(resource, cx),
            used_gen: g,
            used_tick: t,
            used_at: now,
            bytes: 0,
            is_avatar,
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
                        // Do not force a repaint of every page while the window is inactive:
                        // frames can be throttled even though visible images are still on screen.
                        if freed && WINDOW_ACTIVE.load(Ordering::Relaxed) {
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
    fn evict_key(
        &mut self,
        key: u64,
        cx: &mut App,
        current_window: Option<&mut Window>,
    ) -> bool {
        if let Some(entry) = self.items.remove(&key) {
            self.total = self.total.saturating_sub(entry.bytes);
            if let Some(Ok(img)) = entry.item.get() {
                // ImageCache::load runs while GPUI has temporarily removed the
                // current window from App.windows. Pass it explicitly so its
                // own texture atlas is evicted as well as every other window.
                cx.drop_image(img, current_window);
            }
            true
        } else {
            false
        }
    }

    fn evict_lru(&mut self, cx: &mut App, current_window: Option<&mut Window>) -> bool {
        let victim = lru_victim(
            self.items.iter().map(|(key, entry)| (*key, entry.is_avatar, entry.used_gen, entry.used_tick)),
        );
        victim.is_some_and(|key| self.evict_key(key, cx, current_window))
    }

    fn evict_lru_avatar(&mut self, cx: &mut App, current_window: Option<&mut Window>) -> bool {
        let victim = lru_avatar_victim(
            self.items.iter().map(|(key, entry)| (*key, entry.is_avatar, entry.used_gen, entry.used_tick)),
        );
        victim.is_some_and(|key| self.evict_key(key, cx, current_window))
    }

    /// Free pages older than the warm navigation window when the global cache is pressured.
    /// Recent pages remain reusable on Back/Forward while they fit inside the same hard caps.
    fn trim(&mut self, cx: &mut App) -> bool {
        let oldest_warm = oldest_warm_generation(self.gen_);
        self.trim_where(|entry| entry.used_gen < oldest_warm, cx)
    }

    /// Like `trim`, and also frees off-screen images from the active page after scrolling
    /// settles. The two most recently visited pages are not treated as off-screen.
    fn trim_off_screen(&mut self, cx: &mut App) -> bool {
        let now = std::time::Instant::now();
        let gen_ = self.gen_;
        let window_active = WINDOW_ACTIVE.load(Ordering::Relaxed);
        self.trim_where(
            |entry| {
                should_trim_off_screen_entry(
                    entry.used_gen,
                    gen_,
                    entry.used_at + OFF_SCREEN_AFTER >= now,
                    window_active,
                )
            },
            cx,
        )
    }

    /// Frees eligible images, least recently shown first, until both the byte
    /// budget and the entry-count limit have comfortable headroom.
    fn trim_where(&mut self, may_free: impl Fn(&Entry) -> bool, cx: &mut App) -> bool {
        if !cache_over_limit(self.total, self.items.len()) {
            return false;
        }
        // Keep the bounded avatar warm set ahead of old/off-screen thumbnails.
        let mut old: Vec<(bool, u64, u64, u64)> = self.items.iter()
            .filter(|(_, entry)| may_free(entry))
            .map(|(key, entry)| (entry.is_avatar, entry.used_gen, entry.used_tick, *key))
            .collect();
        old.sort_unstable();
        let mut freed = false;
        for (_, _, _, k) in old {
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
/// After it draws, only pages older than the bounded warm window are eligible for
/// navigation cleanup. Recent Back/Forward pages keep their decoded images when budget allows.
pub fn on_navigate(cx: &mut App) {
    let Some(images) = cx.try_global::<Images>().map(|i| i.0.clone()) else { return };
    images.update(cx, |c, _| c.gen_ += 1);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(1500)).await;
        let _ = cx.update(|cx| {
            let freed = images.update(cx, |c, cx| c.trim(cx));
            if freed && WINDOW_ACTIVE.load(Ordering::Relaxed) {
                crate::ui::app::refresh_all_pages(cx);
            }
        });
    })
    .detach();
}


#[cfg(test)]
mod memory_bound_tests {
    use super::{
        cache_over_limit, cache_trimmed, highest_priority_index, is_avatar_url,
        is_image_queue_pressure, lru_avatar_victim, lru_victim, oldest_warm_generation,
        should_trim_off_screen_entry,
        ImageQueuePressure, ImageRequest, ImageWorkQueue, RenderImage, BUDGET_BYTES,
        MAX_CACHE_ENTRIES, MAX_CACHED_AVATAR_ENTRIES, PENDING_IMAGE_LOADS,
        WARM_PAGE_GENERATIONS,
    };
    use futures::channel::oneshot;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    fn request(
        url: &str,
        priority: u64,
    ) -> (ImageRequest, oneshot::Receiver<anyhow::Result<Arc<RenderImage>>>) {
        let (result, receiver) = oneshot::channel();
        (
            ImageRequest {
                url: url.to_string(),
                result,
                priority: Arc::new(AtomicU64::new(priority)),
                queued_at: std::time::Instant::now(),
            },
            receiver,
        )
    }

    #[test]
    fn visible_request_is_selected_before_older_queued_images() {
        let (old, _old_rx) = request("old", 1);
        let (middle, _middle_rx) = request("middle", 2);
        let (visible, _visible_rx) = request("visible", 3);
        let mut requests = vec![old, middle, visible];
        assert_eq!(highest_priority_index(&requests), Some(2));

        // A redraw after returning to an old area promotes that existing request.
        requests[0].priority.store(4, Ordering::Relaxed);
        assert_eq!(highest_priority_index(&requests), Some(0));
    }

    #[test]
    fn newly_visible_image_displaces_the_lowest_priority_queued_request() {
        let queue = ImageWorkQueue::default();
        let mut receivers = Vec::new();
        for priority in 0..PENDING_IMAGE_LOADS as u64 {
            let (queued, receiver) = request(&format!("queued-{priority}"), priority);
            assert!(queue.try_push(queued).is_ok());
            receivers.push(receiver);
        }
        assert_eq!(queue.requests.lock().unwrap().len(), PENDING_IMAGE_LOADS);

        let (visible, _visible_rx) = request("visible", PENDING_IMAGE_LOADS as u64 + 100);
        assert!(queue.try_push(visible).is_ok());
        assert_eq!(queue.requests.lock().unwrap().len(), PENDING_IMAGE_LOADS);
        let displaced = receivers[0].try_recv().unwrap().unwrap();
        assert!(is_image_queue_pressure(displaced.as_ref().unwrap_err()));
        assert_eq!(queue.pop_next().url, "visible");
    }

    #[test]
    fn queue_pressure_is_transient_and_distinct_from_real_image_failures() {
        assert!(is_image_queue_pressure(&anyhow::Error::new(ImageQueuePressure::Full)));
        assert!(is_image_queue_pressure(&anyhow::Error::new(ImageQueuePressure::Evicted)));
        assert!(!is_image_queue_pressure(&anyhow::anyhow!("image decode failed")));
        assert!(!is_image_queue_pressure(&anyhow::anyhow!("network request failed")));
    }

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
    fn inactive_windows_never_trim_the_current_visible_page_as_off_screen() {
        // A stale last-drawn timestamp can mean "window inactive", not "scrolled away".
        assert!(!should_trim_off_screen_entry(10, 10, false, false));
        assert!(should_trim_off_screen_entry(10, 10, false, true));
        assert!(!should_trim_off_screen_entry(10, 10, true, true));
        // Generations older than the bounded warm window remain eligible while inactive.
        assert!(should_trim_off_screen_entry(7, 10, true, false));
    }

    #[test]
    fn recent_page_generations_stay_warm_until_memory_pressure() {
        assert_eq!(WARM_PAGE_GENERATIONS, 3);
        assert_eq!(oldest_warm_generation(0), 0);
        assert_eq!(oldest_warm_generation(1), 0);
        assert_eq!(oldest_warm_generation(2), 0);
        assert_eq!(oldest_warm_generation(3), 1);
        assert_eq!(oldest_warm_generation(10), 8);
        assert!((8..=10).all(|generation| generation >= oldest_warm_generation(10)));
        assert!(7 < oldest_warm_generation(10));
    }

    #[test]
    fn avatar_urls_are_recognized_only_on_youtube_avatar_hosts() {
        assert!(is_avatar_url("https://yt3.ggpht.com/abc=s240-c-k"));
        assert!(is_avatar_url("https://yt3.googleusercontent.com/abc=s240"));
        assert!(!is_avatar_url("https://i.ytimg.com/vi/video/hq720.jpg"));
        assert!(!is_avatar_url("https://yt3.ggpht.com.evil.example/avatar"));
    }

    #[test]
    fn avatar_retention_prefers_thumbnail_eviction_and_keeps_a_bounded_avatar_set() {
        assert_eq!(MAX_CACHED_AVATAR_ENTRIES, 64);
        assert_eq!(
            lru_victim([(10, true, 0, 99), (20, false, 1, 1), (30, false, 1, 2)]),
            Some(20)
        );
        assert_eq!(
            lru_avatar_victim([(10, false, 0, 1), (20, true, 0, 99), (30, true, 1, 2)]),
            Some(20)
        );
        assert_eq!(
            lru_victim([(20, true, 1, 8), (30, true, 1, 2), (40, true, 1, 5)]),
            Some(30)
        );
    }
}
