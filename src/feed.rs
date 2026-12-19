//! Subscription feed: parallel per-channel fetching with caching (like FreeTube's local feed).
use crate::api::types::*;
use crate::api::{innertube, services};
use crate::store::{self, Subscription};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const VIDEOS_TAB: &str = "EgZ2aWRlb3PyBgQKAjoA";
pub const SHORTS_TAB: &str = "EgZzaG9ydHPyBgUKA5oBAA==";
pub const LIVE_TAB: &str = "EgdzdHJlYW1z8gYECgJ6AA==";

/// Maximum number of full VideoItem models retained by one Home/Subscriptions feed page.
pub const MAX_FEED_ITEMS: usize = 500;
/// Per-channel persisted feed bound.
pub const MAX_CHANNEL_FEED_ITEMS: usize = 120;
/// Maximum compact metadata rows retained by one Home/Subscriptions feed.
pub const MAX_FEED_METADATA_ITEMS: usize = store::FEED_VIDEO_CACHE_MAX_ITEMS as usize;

/// Sort, deduplicate, and retain the newest entries in a combined feed.
pub fn bounded_feed(mut videos: Vec<VideoItem>) -> Vec<VideoItem> {
    sort_feed(&mut videos);
    videos.truncate(MAX_FEED_ITEMS);
    videos
}

/// Bound one channel cache independently of the number of followed channels.
pub fn bounded_channel_feed(mut videos: Vec<VideoItem>) -> Vec<VideoItem> {
    sort_feed(&mut videos);
    videos.truncate(MAX_CHANNEL_FEED_ITEMS);
    videos
}

pub fn sort_feed_metadata(videos: &mut Vec<FeedVideoMetadata>) {
    videos.sort_by(|a, b| b.published_ts.unwrap_or(0).cmp(&a.published_ts.unwrap_or(0)));
    let mut seen = std::collections::HashSet::new();
    videos.retain(|video| seen.insert(video.id.clone()));
}

/// Keep the newest metadata rows within a finite page-state bound.
pub fn bounded_feed_metadata(mut videos: Vec<FeedVideoMetadata>) -> Vec<FeedVideoMetadata> {
    sort_feed_metadata(&mut videos);
    videos.truncate(MAX_FEED_METADATA_ITEMS);
    videos
}

/// Compact aggregate for Subscriptions, retaining the newest unique metadata rows across cached channels.
pub fn cached_feed_metadata(channel_filter: Option<&[String]>) -> (Vec<FeedVideoMetadata>, Option<i64>) {
    let mut all = Vec::new();
    let mut oldest: Option<i64> = None;
    for subscription in store::subscriptions() {
        if channel_filter.is_some_and(|filter| !filter.contains(&subscription.channel_id)) {
            continue;
        }
        if let Some((mut videos, fetched_at)) = store::feed_cache_get_metadata(&subscription.channel_id) {
            oldest = Some(oldest.map_or(fetched_at, |value: i64| value.min(fetched_at)));
            for video in &mut videos {
                if video.channel_id.is_none() { video.channel_id = Some(subscription.channel_id.clone()); }
                if video.channel_name.is_empty() { video.channel_name = subscription.name.clone(); }
                if video.channel_avatar.is_none() { video.channel_avatar = subscription.avatar.clone(); }
            }
            videos.truncate(MAX_CHANNEL_FEED_ITEMS);
            all.extend(videos);
            // Avoid allowing a very large subscription list to build an
            // unbounded temporary metadata Vec before the final sort.
            if all.len() > MAX_FEED_METADATA_ITEMS * 2 {
                all = bounded_feed_metadata(all);
            }
        }
    }
    (bounded_feed_metadata(all), oldest)
}

pub fn cached_feed(channel_filter: Option<&[String]>) -> (Vec<VideoItem>, Option<i64>) {
    let subs = store::subscriptions();
    let mut all = Vec::new();
    let mut oldest: Option<i64> = None;
    for s in subs {
        if let Some(f) = channel_filter {
            if !f.contains(&s.channel_id) {
                continue;
            }
        }
        if let Some((vids, at)) = store::feed_cache_get(&s.channel_id) {
            oldest = Some(oldest.map_or(at, |o: i64| o.min(at)));
            all.extend(vids);
            // Cap intermediate growth too: many subscriptions must not build
            // an unbounded temporary Vec before the aggregate feed is sorted.
            if all.len() > MAX_FEED_ITEMS * 2 {
                all = bounded_feed(all);
            }
        }
    }
    (bounded_feed(all), oldest)
}

pub fn sort_feed(v: &mut Vec<VideoItem>) {
    v.sort_by(|a, b| b.published_ts.unwrap_or(0).cmp(&a.published_ts.unwrap_or(0)));
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(x.id.clone()));
}

fn fetch_channel(sub: &Subscription, full: bool, shorts: bool, live: bool) -> Option<Vec<VideoItem>> {
    let mut out: Vec<VideoItem> = Vec::new();
    let mut ok = false;
    if full {
        if let Ok(p) = innertube::channel(&sub.channel_id, Some(VIDEOS_TAB)) {
            ok = true;
            // refresh name/avatar in subscription list
            if !p.info.name.is_empty() {
                store::subscribe(&sub.channel_id, &p.info.name, p.info.avatar.as_deref());
            }
            let rss_dates = None::<()>;
            let _ = rss_dates;
            out.extend(p.page.items.into_iter().filter_map(|i| match i {
                Item::Video(v) => Some(v),
                _ => None,
            }));
            for (tab, flag) in [(SHORTS_TAB, shorts), (LIVE_TAB, live)] {
                if flag {
                    if let Ok(t) = innertube::channel(&sub.channel_id, Some(tab)) {
                        out.extend(t.page.items.into_iter().filter_map(|i| match i {
                            Item::Video(mut v) => {
                                if v.channel_name.is_empty() {
                                    v.channel_name = sub.name.clone();
                                }
                                v.channel_id.get_or_insert(sub.channel_id.clone());
                                // shorts lack dates; place them by fetch time ordering
                                if v.published_ts.is_none() {
                                    v.published_ts = Some(crate::api::json::now() - 7 * 86400);
                                }
                                Some(v)
                            }
                            _ => None,
                        }));
                    }
                }
            }
        }
    }
    if !ok {
        if let Ok((_, vids)) = services::channel_rss(&sub.channel_id) {
            ok = true;
            out = vids;
            if !shorts {
                out.retain(|v| !v.is_short);
            }
        }
    }
    if !ok {
        return None;
    }
    for v in out.iter_mut() {
        if v.channel_name.is_empty() {
            v.channel_name = sub.name.clone();
        }
        v.channel_id.get_or_insert(sub.channel_id.clone());
        if v.channel_avatar.is_none() {
            v.channel_avatar = sub.avatar.clone();
        }
    }
    Some(out)
}

/// Refreshes per-channel caches and returns the number of channels that failed.
fn refresh_channels(
    channel_filter: Option<Vec<String>>,
    progress: impl Fn(usize, usize) + Send + Sync + 'static,
) -> usize {
    let settings = store::settings_snapshot();
    let full = settings.feed_source != "rss";
    let (shorts, live) = (settings.feed_include_shorts && !settings.hide_shorts, settings.feed_include_live);
    let subscriptions: Vec<Subscription> = store::subscriptions()
        .into_iter()
        .filter(|subscription| channel_filter.as_ref().map(|filter| filter.contains(&subscription.channel_id)).unwrap_or(true))
        .collect();
    let total = subscriptions.len();
    let subscriptions = Arc::new(subscriptions);
    let next = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));
    let progress = Arc::new(progress);
    let workers = 8.min(total.max(1));
    let mut handles = Vec::new();
    for _ in 0..workers {
        let (subscriptions, next, done, failed, progress) =
            (subscriptions.clone(), next.clone(), done.clone(), failed.clone(), progress.clone());
        handles.push(std::thread::spawn(move || loop {
            let index = next.fetch_add(1, Ordering::SeqCst);
            let Some(subscription) = subscriptions.get(index) else { break };
            match fetch_channel(subscription, full, shorts, live) {
                Some(videos) => {
                    let videos = bounded_channel_feed(videos);
                    let namespace = store::feed_channel_namespace(&subscription.channel_id);
                    let _ = store::feed_video_cache_put(&namespace, &videos);
                    store::feed_cache_put(&subscription.channel_id, &videos);
                }
                None => { failed.fetch_add(1, Ordering::SeqCst); }
            }
            let completed = done.fetch_add(1, Ordering::SeqCst) + 1;
            progress(completed, total);
        }));
    }
    for handle in handles { let _ = handle.join(); }
    failed.load(Ordering::SeqCst)
}

/// Refreshes and returns only compact metadata for the Subscriptions page.
pub fn refresh_metadata(
    channel_filter: Option<Vec<String>>,
    progress: impl Fn(usize, usize) + Send + Sync + 'static,
) -> (Vec<FeedVideoMetadata>, usize) {
    let filter = channel_filter.clone();
    let failed = refresh_channels(channel_filter, progress);
    let (videos, _) = cached_feed_metadata(filter.as_deref());
    (videos, failed)
}

/// Full-model variant retained for Home's current recommendation-mixing path.
pub fn refresh(
    channel_filter: Option<Vec<String>>,
    progress: impl Fn(usize, usize) + Send + Sync + 'static,
) -> (Vec<VideoItem>, usize) {
    let filter = channel_filter.clone();
    let failed = refresh_channels(channel_filter, progress);
    let (videos, _) = cached_feed(filter.as_deref());
    (videos, failed)
}

#[cfg(test)]
mod feed_memory_tests {
    use super::{bounded_channel_feed, bounded_feed, bounded_feed_metadata, MAX_CHANNEL_FEED_ITEMS, MAX_FEED_ITEMS, MAX_FEED_METADATA_ITEMS};
    use crate::api::types::{FeedVideoMetadata, VideoItem};

    fn videos(count: usize) -> Vec<VideoItem> {
        (0..count).map(|index| VideoItem {
            id: format!("video-{index}"),
            published_ts: Some(index as i64),
            ..Default::default()
        }).collect()
    }

    #[test]
    fn combined_feed_keeps_only_the_newest_unique_items() {
        let mut items = videos(MAX_FEED_ITEMS + 25);
        items.push(items[MAX_FEED_ITEMS - 1].clone());
        let bounded = bounded_feed(items);
        assert_eq!(bounded.len(), MAX_FEED_ITEMS);
        assert_eq!(bounded.first().and_then(|video| video.published_ts), Some((MAX_FEED_ITEMS + 24) as i64));
        assert_eq!(bounded.last().and_then(|video| video.published_ts), Some(25));
        let mut ids = std::collections::HashSet::new();
        assert!(bounded.iter().all(|video| ids.insert(video.id.as_str())));
    }

    #[test]
    fn one_channel_cache_has_its_own_smaller_bound() {
        let bounded = bounded_channel_feed(videos(MAX_CHANNEL_FEED_ITEMS + 10));
        assert_eq!(bounded.len(), MAX_CHANNEL_FEED_ITEMS);
        assert_eq!(bounded.first().and_then(|video| video.published_ts), Some((MAX_CHANNEL_FEED_ITEMS + 9) as i64));
    }

    #[test]
    fn metadata_page_is_globally_bounded_and_keeps_the_newest_unique_rows() {
        let mut metadata: Vec<_> = (0..MAX_FEED_METADATA_ITEMS + 25)
            .map(|index| FeedVideoMetadata {
                id: format!("metadata-{index}"),
                published_ts: Some(index as i64),
                ..Default::default()
            })
            .collect();
        metadata.push(metadata[MAX_FEED_METADATA_ITEMS - 1].clone());
        let bounded = bounded_feed_metadata(metadata);
        assert_eq!(bounded.len(), MAX_FEED_METADATA_ITEMS);
        assert_eq!(bounded.first().and_then(|video| video.published_ts), Some((MAX_FEED_METADATA_ITEMS + 24) as i64));
        assert_eq!(bounded.last().and_then(|video| video.published_ts), Some(25));
    }
}
