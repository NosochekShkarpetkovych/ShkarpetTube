use crate::api::types::Item;
use crate::store;

/// Bumped when the cached items or continuation format changes.
const CACHE_VERSION: i64 = 3;
const HOME_CACHE_FRESH_SECS: i64 = 45 * 60;
const HOME_CACHE_MAX_AGE_SECS: i64 = 3 * 24 * 3600;

/// Where the home feed comes from, so a cached feed is only shown for the same source.
fn feed_source() -> &'static str {
    if crate::api::web::connected() {
        "web"
    } else if crate::api::auth::signed_in() {
        "account"
    } else {
        "local"
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CachedHome {
    version: i64,
    source: String,
    at: i64,
    items: Vec<Item>,
    #[serde(default)]
    continuation: Option<String>,
}

fn cache_age_is_valid(at: i64, now: i64) -> bool {
    let age = now.saturating_sub(at);
    (0..=HOME_CACHE_MAX_AGE_SECS).contains(&age)
}

fn cache_is_fresh(at: i64, now: i64) -> bool {
    cache_age_is_valid(at, now) && now.saturating_sub(at) <= HOME_CACHE_FRESH_SECS
}

/// Only a fresh feed is displayed. Expired data is never flashed while a refresh runs.
pub(super) fn cached_home() -> Option<(Vec<Item>, Option<String>)> {
    if crate::incognito::active() {
        return None;
    }
    let cache: CachedHome = serde_json::from_str(&store::kv_get("home_cache")?).ok()?;
    let now = crate::api::json::now();
    if cache.version != CACHE_VERSION
        || cache.source != feed_source()
        || !cache_is_fresh(cache.at, now)
        || cache.items.is_empty()
    {
        return None;
    }
    Some((cache.items, cache.continuation))
}

pub(super) fn save_home(items: &[Item], continuation: Option<&str>) {
    if crate::incognito::active() || items.is_empty() {
        return;
    }
    let cache = CachedHome {
        version: CACHE_VERSION,
        source: feed_source().to_string(),
        at: crate::api::json::now(),
        items: items.to_vec(),
        continuation: continuation.map(str::to_string),
    };
    if let Ok(value) = serde_json::to_string(&cache) {
        store::kv_set("home_cache", &value);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        cache_age_is_valid, cache_is_fresh, HOME_CACHE_FRESH_SECS, HOME_CACHE_MAX_AGE_SECS,
    };

    #[test]
    fn freshness_is_45_minutes_and_max_age_is_three_days() {
        let now = 1_800_000_000;
        assert!(cache_age_is_valid(now, now));
        assert!(cache_is_fresh(now, now));
        assert!(cache_is_fresh(now - HOME_CACHE_FRESH_SECS, now));
        assert!(!cache_is_fresh(now - HOME_CACHE_FRESH_SECS - 1, now));
        assert!(cache_age_is_valid(now - HOME_CACHE_MAX_AGE_SECS, now));
        assert!(!cache_age_is_valid(now - HOME_CACHE_MAX_AGE_SECS - 1, now));
        assert!(!cache_age_is_valid(now + 1, now));
    }
}
