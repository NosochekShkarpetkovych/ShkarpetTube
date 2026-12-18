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

/// Refreshes the feed for all (or filtered) subscriptions. `progress(done, total)` is called from worker threads.
pub fn refresh(channel_filter: Option<Vec<String>>, progress: impl Fn(usize, usize) + Send + Sync + 'static) -> (Vec<VideoItem>, usize) {
    let s = store::settings_snapshot();
    let full = s.feed_source != "rss";
    let (shorts, live) = (s.feed_include_shorts && !s.hide_shorts, s.feed_include_live);
    let subs: Vec<Subscription> = store::subscriptions()
        .into_iter()
        .filter(|x| channel_filter.as_ref().map(|f| f.contains(&x.channel_id)).unwrap_or(true))
        .collect();
    let total = subs.len();
    let subs = Arc::new(subs);
    let next = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));
    let progress = Arc::new(progress);
    let workers = 8.min(total.max(1));
    let mut handles = Vec::new();
    for _ in 0..workers {
        let (subs, next, done, failed, progress) = (subs.clone(), next.clone(), done.clone(), failed.clone(), progress.clone());
        handles.push(std::thread::spawn(move || {
            loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(sub) = subs.get(i) else { break };
                match fetch_channel(sub, full, shorts, live) {
                    Some(v) => store::feed_cache_put(&sub.channel_id, &v),
                    None => {
                        failed.fetch_add(1, Ordering::SeqCst);
                    }
                }
                let d = done.fetch_add(1, Ordering::SeqCst) + 1;
                progress(d, total);
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    let filter = channel_filter.as_deref();
    let (feed, _) = cached_feed(filter);
    (feed, failed.load(Ordering::SeqCst))
}


#[cfg(test)]
mod feed_memory_tests {
    use super::{bounded_channel_feed, bounded_feed, MAX_CHANNEL_FEED_ITEMS, MAX_FEED_ITEMS};
    use crate::api::types::VideoItem;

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
}
