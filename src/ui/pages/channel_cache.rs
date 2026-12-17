use crate::api::types::{ChannelItem, ChannelTab, Item, SortChip};
use crate::store;

const CACHE_VERSION: u8 = 1;
const CACHE_FRESH_SECS: i64 = 45 * 60;
const CACHE_MAX_AGE_SECS: i64 = 3 * 24 * 3600;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct CachedChannel {
    pub(super) version: u8,
    pub(super) at: i64,
    pub(super) info: ChannelItem,
    pub(super) banner: Option<String>,
    pub(super) tabs: Vec<ChannelTab>,
    pub(super) items: Vec<Item>,
    pub(super) continuation: Option<String>,
    pub(super) sort_chips: Vec<SortChip>,
}

fn cache_key(channel_id: &str, tab_params: Option<&str>, region: &str, language: &str, hide_shorts: bool) -> String {
    format!("channel_cache_v{CACHE_VERSION}:{channel_id}:{region}:{language}:{}:hide_shorts={hide_shorts}", tab_params.unwrap_or("default"))
}

fn cache_age_is_valid(at: i64, now: i64) -> bool {
    let age = now.saturating_sub(at);
    (0..=CACHE_MAX_AGE_SECS).contains(&age)
}

fn cache_is_fresh(at: i64, now: i64) -> bool {
    cache_age_is_valid(at, now) && now.saturating_sub(at) <= CACHE_FRESH_SECS
}

pub(super) fn load(channel_id: &str, tab_params: Option<&str>, region: &str, language: &str, hide_shorts: bool) -> Option<CachedChannel> {
    if crate::incognito::active() {
        return None;
    }
    let key = cache_key(channel_id, tab_params, region, language, hide_shorts);
    let cache: CachedChannel = serde_json::from_str(&store::kv_get(&key)?).ok()?;
    if cache.version != CACHE_VERSION
        || cache.info.id != channel_id
        || !cache_is_fresh(cache.at, crate::api::json::now())
        || cache.items.is_empty()
    {
        return None;
    }
    Some(cache)
}

pub(super) fn save(
    pub(super) info: &ChannelItem,
    pub(super) banner: Option<&str>,
    pub(super) tabs: &[ChannelTab],
    tab_params: Option<&str>,
    pub(super) items: &[Item],
    pub(super) continuation: Option<&str>,
    pub(super) sort_chips: &[SortChip],
    region: &str,
    language: &str,
    hide_shorts: bool,
) {
    if crate::incognito::active() || items.is_empty() {
        return;
    }
    let cache = CachedChannel {
        version: CACHE_VERSION,
        at: crate::api::json::now(),
        info: info.clone(),
        banner: banner.map(str::to_string),
        tabs: tabs.to_vec(),
        items: items.to_vec(),
        continuation: continuation.map(str::to_string),
        sort_chips: sort_chips.to_vec(),
    };
    if let Ok(value) = serde_json::to_string(&cache) {
        store::kv_set(&cache_key(&info.id, tab_params, region, language, hide_shorts), &value);
    }
}

#[cfg(test)]
mod tests {
    use super::{cache_age_is_valid, cache_is_fresh, CACHE_FRESH_SECS, CACHE_MAX_AGE_SECS};

    #[test]
    fn cache_is_fresh_for_45_minutes_and_rejects_future_or_old_entries() {
        let now = 1_800_000_000;
        assert!(cache_age_is_valid(now, now));
        assert!(cache_is_fresh(now, now));
        assert!(cache_is_fresh(now - CACHE_FRESH_SECS, now));
        assert!(!cache_is_fresh(now - CACHE_FRESH_SECS - 1, now));
        assert!(cache_age_is_valid(now - CACHE_MAX_AGE_SECS, now));
        assert!(!cache_age_is_valid(now - CACHE_MAX_AGE_SECS - 1, now));
        assert!(!cache_age_is_valid(now + 1, now));
    }
}
