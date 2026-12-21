use crate::api::types::HomeFeedEntry;
use crate::store;

/// Bumped when the compact Home metadata or cache identity format changes.
const CACHE_VERSION: i64 = 7;
const HOME_CACHE_FRESH_SECS: i64 = 45 * 60;
const HOME_CACHE_MAX_AGE_SECS: i64 = 3 * 24 * 3600;
pub(super) const MAX_HOME_ITEMS: usize = store::FEED_VIDEO_CACHE_MAX_ITEMS as usize;

/// Keep metadata bounded independently of the much smaller resident VideoItem LRU.
pub(super) fn limit_items(mut items: Vec<HomeFeedEntry>) -> Vec<HomeFeedEntry> {
    items.truncate(MAX_HOME_ITEMS);
    items
}

fn feed_source() -> &'static str {
    if crate::api::web::connected() {
        "web"
    } else if crate::api::auth::signed_in() {
        "account"
    } else {
        "local"
    }
}

/// Browser cache namespaces use the random key already stored with the signed-in
/// session. Missing identity fails closed rather than falling back to account text.
fn web_identity_namespace(key: Option<u64>) -> Option<String> {
    key.map(|key| format!("web:{key}"))
}

/// Each Home tab and signed-in identity gets a separate backing namespace.
/// Unknown account identities fail closed instead of sharing another account's cache.
pub(super) fn feed_namespace(chip: usize) -> Option<String> {
    if crate::incognito::active() {
        return None;
    }
    let source = feed_source();
    let identity = match source {
        "web" => web_identity_namespace(crate::api::web::cache_identity_key())?,
        "account" => format!("tv:{}", crate::api::auth::account_cache_key()?),
        _ => "local".to_string(),
    };
    let settings = store::settings_snapshot();
    Some(format!(
        "home:{chip}:{source}:{identity}:{}:{}",
        settings.region, settings.language
    ))
}

#[derive(serde::Deserialize)]
struct CachedHomeHeader {
    version: i64,
    namespace: String,
    at: i64,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CachedHome {
    version: i64,
    namespace: String,
    at: i64,
    items: Vec<HomeFeedEntry>,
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

/// Only a fresh, identity-matched metadata snapshot is displayed.
pub(super) fn cached_home(namespace: &str) -> Option<(Vec<HomeFeedEntry>, Option<String>)> {
    if crate::incognito::active() || namespace.is_empty() {
        return None;
    }
    let raw = store::kv_get("home_cache")?;
    // Inspect the small header first. Version 5 used account-name-derived namespaces;
    // reject it before reading metadata from the previous identity scheme.
    let header: CachedHomeHeader = serde_json::from_str(&raw).ok()?;
    let now = crate::api::json::now();
    if header.version != CACHE_VERSION
        || header.namespace != namespace
        || !cache_is_fresh(header.at, now)
    {
        return None;
    }
    let cache: CachedHome = serde_json::from_str(&raw).ok()?;
    if cache.items.is_empty() {
        return None;
    }
    let items = limit_items(cache.items);
    let continuation = (items.len() < MAX_HOME_ITEMS).then_some(cache.continuation).flatten();
    Some((items, continuation))
}

pub(super) fn save_home(
    items: &[HomeFeedEntry],
    continuation: Option<&str>,
    namespace: &str,
) {
    if crate::incognito::active() || namespace.is_empty() || items.is_empty() {
        return;
    }
    let items = limit_items(items.to_vec());
    let continuation = (items.len() < MAX_HOME_ITEMS).then(|| continuation.map(str::to_string)).flatten();
    let cache = CachedHome {
        version: CACHE_VERSION,
        namespace: namespace.to_string(),
        at: crate::api::json::now(),
        items,
        continuation,
    };
    if let Ok(value) = serde_json::to_string(&cache) {
        store::kv_set("home_cache", &value);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        cache_age_is_valid, cache_is_fresh, limit_items, web_identity_namespace,
        HOME_CACHE_FRESH_SECS, HOME_CACHE_MAX_AGE_SECS, MAX_HOME_ITEMS,
    };
    use crate::api::types::HomeFeedEntry;

    #[test]
    fn home_metadata_count_is_bounded_above_stage_one_limit() {
        let items = (0..MAX_HOME_ITEMS + 10)
            .map(|index| HomeFeedEntry::Video(crate::api::types::FeedVideoMetadata {
                id: format!("home-{index}"),
                ..Default::default()
            }))
            .collect();
        assert_eq!(limit_items(items).len(), MAX_HOME_ITEMS);
        assert!(MAX_HOME_ITEMS > crate::feed::MAX_FEED_ITEMS);
    }

    #[test]
    fn browser_namespace_uses_only_the_persisted_random_session_key() {
        assert_eq!(web_identity_namespace(Some(42)), Some("web:42".to_string()));
        assert_eq!(web_identity_namespace(None), None);
        assert_ne!(web_identity_namespace(Some(42)), web_identity_namespace(Some(43)));
    }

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
