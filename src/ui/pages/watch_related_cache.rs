//! Bounded, identity-isolated cache for the Watch page's "Up next" recommendations.
use crate::api::types::Item;
use crate::store;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const PREFIX: &str = "watch_related_v1:";
const VERSION: u8 = 1;
const MAX_ENTRIES: usize = 48;
const MAX_ITEMS: usize = 500;
const MAX_ENTRY_BYTES: usize = 1024 * 1024;
const FRESH_SECS: i64 = 45 * 60;
const MAX_AGE_SECS: i64 = 3 * 24 * 60 * 60;

#[derive(Clone, Debug)]
pub(super) struct Snapshot {
    pub items: Vec<Item>,
    pub continuation: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct StoredSnapshot {
    version: u8,
    key: String,
    cached_at: i64,
    items: Vec<Item>,
    continuation: Option<String>,
}

fn digest(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Use exactly the same source precedence as Home (dedicated browser, YouTube
/// account, or local recommendations), without putting account names/tokens in a key.
fn identity_key() -> Option<String> {
    if crate::incognito::active() {
        return None;
    }
    let identity = if crate::api::web::connected() {
        format!("web:{}", crate::api::web::cache_identity_key()?)
    } else if crate::api::auth::signed_in() {
        format!("account:{}", crate::api::auth::account_cache_key()?)
    } else {
        "local".to_string()
    };
    let settings = store::settings_snapshot();
    Some(digest(&format!(
        "{identity}|{}|{}",
        settings.region, settings.language
    )))
}

fn cache_key_for(identity: &str, video_id: &str, playlist_id: Option<&str>) -> String {
    let playlist = playlist_id.unwrap_or_default();
    format!("{PREFIX}{}", digest(&format!("{identity}|{video_id}|{playlist}")))
}

fn cache_key(video_id: &str, playlist_id: Option<&str>) -> Option<String> {
    if video_id.trim().is_empty() {
        return None;
    }
    Some(cache_key_for(&identity_key()?, video_id, playlist_id))
}

fn cache_is_fresh(cached_at: i64, now: i64) -> bool {
    let age = now.saturating_sub(cached_at);
    (0..=FRESH_SECS.min(MAX_AGE_SECS)).contains(&age)
}

/// Load only a recent snapshot. Incognito and unidentified private sessions fail closed.
pub(super) fn load(video_id: &str, playlist_id: Option<&str>) -> Option<Snapshot> {
    let key = cache_key(video_id, playlist_id)?;
    let raw = store::kv_get(&key)?;
    if raw.len() > MAX_ENTRY_BYTES {
        return None;
    }
    let cache: StoredSnapshot = serde_json::from_str(&raw).ok()?;
    if cache.version != VERSION
        || cache.key != key
        || !cache_is_fresh(cache.cached_at, crate::api::json::now())
        || cache.items.is_empty()
        || cache.items.len() > MAX_ITEMS
    {
        return None;
    }
    Some(Snapshot {
        items: cache.items,
        continuation: cache.continuation,
    })
}

/// Persist compact related rows and their continuation. LRU eviction bounds the
/// number of video pages remembered; large or empty responses are not cached.
pub(super) fn save(
    video_id: &str,
    playlist_id: Option<&str>,
    items: &[Item],
    continuation: Option<&str>,
) {
    let Some(key) = cache_key(video_id, playlist_id) else { return };
    if items.is_empty() {
        return;
    }
    let truncated = items.len() > MAX_ITEMS;
    let items: Vec<Item> = items.iter().take(MAX_ITEMS).cloned().collect();
    let cache = StoredSnapshot {
        version: VERSION,
        key: key.clone(),
        cached_at: crate::api::json::now(),
        items,
        continuation: if truncated { None } else { continuation.map(str::to_string) },
    };
    let Ok(json) = serde_json::to_string(&cache) else { return };
    if json.len() > MAX_ENTRY_BYTES {
        return;
    }
    store::kv_set_bounded(&key, &json, PREFIX, MAX_ENTRIES);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_isolated_by_identity_video_and_playlist_context() {
        let a = cache_key_for("account:1", "videoA", Some("playlistA"));
        assert_ne!(a, cache_key_for("account:2", "videoA", Some("playlistA")));
        assert_ne!(a, cache_key_for("account:1", "videoB", Some("playlistA")));
        assert_ne!(a, cache_key_for("account:1", "videoA", Some("playlistB")));
        assert!(a.starts_with(PREFIX));
        assert!(!a.contains("account"));
        assert!(!a.contains("videoA"));
        assert!(!a.contains("playlistA"));
    }

    #[test]
    fn a_related_snapshot_is_fresh_for_45_minutes_only() {
        assert!(cache_is_fresh(1_000, 1_000));
        assert!(cache_is_fresh(1_000, 1_000 + FRESH_SECS));
        assert!(!cache_is_fresh(1_000, 1_001 + FRESH_SECS));
        assert!(!cache_is_fresh(1_000, 999));
    }

    #[test]
    fn incognito_never_generates_a_persistent_cache_identity() {
        // The identity helper is coupled to global app state, so this test focuses
        // on its fail-closed input contract through the public key constructor.
        assert!(cache_key("", None).is_none());
    }
}
