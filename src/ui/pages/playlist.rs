use crate::api::innertube;
use crate::i18n::{t, tf};
use crate::api::types::*;
use crate::player::controller::player;
use crate::store;
use crate::ui::app::{Route, confirm, navigate, prompt_text};
use crate::ui::cards::*;
use crate::ui::widgets::*;
use crate::ui::*;
use gpui_kit::component::scroll::ScrollbarHandle;

enum Source {
    Remote(String),
    Local(i64),
}

struct PlaylistVideoEntry {
    id: String,
    title: String,
    channel_name: String,
    channel_id: Option<String>,
    duration_secs: Option<u64>,
    duration_text: Option<String>,
    thumbnail: String,
    compact_thumbnail: Option<String>,
    views_text: Option<String>,
    published_text: Option<String>,
    published_ts: Option<i64>,
    is_live: bool,
    is_short: bool,
    is_upcoming: bool,
    playlist_id: Option<String>,
    is_members_only: bool,
    /// Session-bound; kept in RAM only because VideoItem intentionally skips it in Serde.
    feedback_token: Option<String>,
    resident: Option<Arc<VideoItem>>,
}

impl PlaylistVideoEntry {
    fn from_video(video: VideoItem, keep_resident: bool) -> Self {
        Self {
            id: video.id.clone(),
            title: video.title.clone(),
            channel_name: video.channel_name.clone(),
            channel_id: video.channel_id.clone(),
            duration_secs: video.duration_secs,
            duration_text: video.duration_text.clone(),
            thumbnail: video.thumbnail.clone(),
            compact_thumbnail: video.compact_thumbnail.clone(),
            views_text: video.views_text.clone(),
            published_text: video.published_text.clone(),
            published_ts: video.published_ts,
            is_live: video.is_live,
            is_short: video.is_short,
            is_upcoming: video.is_upcoming,
            playlist_id: video.playlist_id.clone(),
            is_members_only: video.is_members_only,
            feedback_token: video.feedback_token.clone(),
            resident: if keep_resident { Some(Arc::new(video)) } else { None },
        }
    }

    fn new(video: VideoItem) -> Self {
        Self::from_video(video, true)
    }

    fn evicted(video: VideoItem) -> Self {
        Self::from_video(video, false)
    }

    fn from_metadata(metadata: store::PlaylistVideoMetadata) -> Self {
        Self {
            id: metadata.id,
            title: metadata.title,
            channel_name: metadata.channel_name,
            channel_id: metadata.channel_id,
            duration_secs: metadata.duration_secs,
            duration_text: metadata.duration_text,
            thumbnail: metadata.thumbnail,
            compact_thumbnail: metadata.compact_thumbnail,
            views_text: metadata.views_text,
            published_text: metadata.published_text,
            published_ts: metadata.published_ts,
            is_live: metadata.is_live,
            is_short: metadata.is_short,
            is_upcoming: metadata.is_upcoming,
            playlist_id: metadata.playlist_id,
            is_members_only: metadata.is_members_only,
            feedback_token: None,
            resident: None,
        }
    }

    /// Keeps card appearance and route behavior intact if the full model is unavailable.
    fn fallback_video(&self) -> VideoItem {
        VideoItem {
            id: self.id.clone(),
            title: self.title.clone(),
            channel_name: self.channel_name.clone(),
            channel_id: self.channel_id.clone(),
            duration_secs: self.duration_secs,
            duration_text: self.duration_text.clone(),
            thumbnail: self.thumbnail.clone(),
            compact_thumbnail: self.compact_thumbnail.clone(),
            views_text: self.views_text.clone(),
            published_text: self.published_text.clone(),
            published_ts: self.published_ts,
            is_live: self.is_live,
            is_short: self.is_short,
            is_upcoming: self.is_upcoming,
            playlist_id: self.playlist_id.clone(),
            is_members_only: self.is_members_only,
            feedback_token: self.feedback_token.clone(),
            ..Default::default()
        }
    }
}

pub struct PlaylistPage {
    source: Source,
    title: String,
    owner: Option<(String, Option<String>)>,
    count_text: Option<String>,
    description: Option<String>,
    videos: Load<Vec<PlaylistVideoEntry>>,
    /// Immutable account/locale namespace captured when this remote playlist was fetched.
    cache_namespace: Option<String>,
    /// Region/language captured for the fetch that produced this playlist snapshot.
    cache_region: Option<String>,
    cache_language: Option<String>,
    /// Account identity used for the cache namespace; prevents reusing old-account data.
    cache_account_key: Option<u64>,
    /// Set only after all current playlist models have been committed to remote backing.
    cache_ready: bool,
    /// Original entry indices that currently own a full VideoItem.
    resident_indices: std::collections::HashSet<usize>,
    continuation: Option<String>,
    /// Continuation tokens already requested, preventing loops across lazy-loaded pages.
    seen_continuations: std::collections::HashSet<String>,
    pages_loaded: usize,
    loading_more: bool,
    load_serial: u64,
    load_failed: bool,
    scroll: ScrollHandle,
    protected: bool,
    info: Option<PlaylistItem>,
    /// loaded through the signed-in account (continuations go there too)
    authed: bool,
    filter: Option<Entity<gpui_kit::component::input::InputState>>,
    /// 0 playlist order, 1 title, 2 longest, 3 shortest, 4 channel
    sort: u8,
}

impl PlaylistPage {
    pub fn remote(id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut s = Self::base(Source::Remote(id.clone()));
        s.make_filter(window, cx);
        let account_key_at_request = crate::api::auth::account_cache_key();
        let settings_at_request = store::settings_snapshot();
        let cache_region = settings_at_request.region.clone();
        let cache_language = settings_at_request.language.clone();
        cx.spawn(async move |this, cx| {
            // Keep the ID in this async task for cache writes. The blocking network request
            // receives its own clone, avoiding a move-after-use ownership error.
            let request_id = id.clone();
            let res = blocking(move || {
                let own = matches!(request_id.as_str(), "WL" | "LL") || request_id.starts_with("LL");
                let signed = crate::api::auth::signed_in();
                if own && signed {
                    return crate::api::auth::playlist(&request_id).map(|p| (p, true));
                }
                match innertube::playlist(&request_id) {
                    Ok(p) if !p.videos.is_empty() || !signed => Ok((p, false)),
                    // private / unlisted: only the owner's account can see it
                    other => crate::api::auth::playlist(&request_id).map(|p| (p, true)).or_else(|e| other.map(|p| (p, false)).map_err(|_| e)),
                }
            }).await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok((p, authed)) => {
                        this.authed = authed;
                        this.cache_account_key = if authed { account_key_at_request } else { None };
                        this.cache_region = Some(cache_region.clone());
                        this.cache_language = Some(cache_language.clone());
                        this.title = p.info.title.clone();
                        this.owner = p.info.channel_name.clone().map(|n| (n, p.info.channel_id.clone()));
                        this.count_text = p.info.video_count_text.clone();
                        this.description = p.description.clone();

                        let namespace_base = if crate::incognito::active() {
                            None
                        } else if authed {
                            match (account_key_at_request, crate::api::auth::account_cache_key()) {
                                (Some(before), Some(now)) if before == now => Some(format!("account:{before}")),
                                _ => None,
                            }
                        } else {
                            Some("public".to_string())
                        };
                        this.cache_namespace = namespace_base
                            .map(|base| format!("{base}:{}:{}", cache_region, cache_language));
                        let namespace = this.remote_cache_namespace().map(str::to_string);
                        this.cache_ready = namespace.as_deref()
                            .is_some_and(|ns| store::playlist_remote_videos_set(ns, &id, &p.videos));
                        let can_back = this.cache_ready;
                        this.videos = Load::Ready(p.videos.into_iter().map(|video| {
                            if can_back { PlaylistVideoEntry::evicted(video) } else { PlaylistVideoEntry::new(video) }
                        }).collect());
                        this.continuation = p.continuation.filter(|token| !token.is_empty());
                        this.seen_continuations.clear();
                        this.pages_loaded = 0;
                        this.info = Some(p.info);
                    }
                    Err(e) => this.videos = Load::Error(e.to_string()),
                }
                cx.notify();
            });
        }).detach();
        s.title = "Playlist".into();
        s
    }

    pub fn local(id: i64, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut s = Self::base(Source::Local(id));
        s.make_filter(window, cx);
        s.reload_local();
        s
    }

    fn make_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx).placeholder(t("Search in playlist")));
        cx.observe(&f, |_, _, cx| cx.notify()).detach();
        self.filter = Some(f);
    }

    /// Video indices after filtering and sorting. Keep the VideoItems in their
    /// original vector: rendering a window must not clone every model in a large playlist.
    fn visible(&self, cx: &App) -> Vec<usize> {
        let q = self.filter.as_ref().map(|f| f.read(cx).value().trim().to_lowercase()).unwrap_or_default();
        let videos = self.videos.ready().map(|v| v.as_slice()).unwrap_or(&[]);
        let mut indices: Vec<usize> = (0..videos.len())
            .filter(|&i| q.is_empty() || videos[i].title.to_lowercase().contains(&q) || videos[i].channel_name.to_lowercase().contains(&q))
            .collect();
        match self.sort {
            1 => indices.sort_by_cached_key(|index| videos[*index].title.to_lowercase()),
            2 => indices.sort_by_key(|index| std::cmp::Reverse(videos[*index].duration_secs.unwrap_or(0))),
            3 => indices.sort_by_key(|index| videos[*index].duration_secs.unwrap_or(u64::MAX)),
            4 => indices.sort_by_cached_key(|index| videos[*index].channel_name.to_lowercase()),
            _ => {}
        }
        indices
    }

    fn base(source: Source) -> Self {
        Self {
            source,
            title: String::new(),
            owner: None,
            count_text: None,
            description: None,
            videos: Load::Loading,
            cache_namespace: None,
            cache_region: None,
            cache_language: None,
            cache_account_key: None,
            cache_ready: false,
            resident_indices: std::collections::HashSet::new(),
            continuation: None,
            seen_continuations: std::collections::HashSet::new(),
            pages_loaded: 0,
            loading_more: false,
            load_serial: 0,
            load_failed: false,
            scroll: ScrollHandle::new(),
            protected: false,
            info: None,
            authed: false,
            filter: None,
            sort: 0,
        }
    }

    fn reload_local(&mut self) {
        if let Source::Local(id) = self.source {
            let pl = store::playlists().into_iter().find(|p| p.id == id);
            self.title = pl.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "Playlist".into());
            self.protected = pl.as_ref().map(|p| p.protected).unwrap_or(false);
            let items = if crate::incognito::active() {
                // Incognito keeps the original all-models-resident behavior. Do one
                // ordered read up front instead of point-reading every row at render.
                store::playlist_items(id).into_iter().map(PlaylistVideoEntry::new).collect::<Vec<_>>()
            } else {
                store::playlist_item_metadata(id).into_iter().map(PlaylistVideoEntry::from_metadata).collect::<Vec<_>>()
            };
            self.count_text = Some(tf!("{0} videos", items.len()));
            self.owner = Some(("You".into(), None));
            self.videos = Load::Ready(items);
            self.resident_indices.clear();
        }
    }

    fn remote_cache_namespace(&self) -> Option<&str> {
        if crate::incognito::active() {
            return None;
        }
        if self.authed && self.cache_account_key != crate::api::auth::account_cache_key() {
            return None;
        }
        let settings = store::settings_snapshot();
        if !playlist_cache_locale_matches(
            self.cache_region.as_deref()?,
            self.cache_language.as_deref()?,
            &settings.region,
            &settings.language,
        ) {
            return None;
        }
        self.cache_namespace.as_deref()
    }

    fn append_videos(&mut self, videos: Vec<VideoItem>) {
        let namespace = self.remote_cache_namespace().map(str::to_owned);
        let playlist_id = match &self.source {
            Source::Remote(id) => Some(id.clone()),
            Source::Local(_) => None,
        };
        if let Some(items) = self.videos.ready_mut() {
            let mut known: std::collections::HashSet<String> = items.iter().map(|item| item.id.clone()).collect();
            let mut appended = Vec::new();
            for video in videos {
                if known.insert(video.id.clone()) {
                    appended.push(video);
                }
            }
            if appended.is_empty() {
                return;
            }
            let persisted = if self.cache_ready {
                match (namespace.as_deref(), playlist_id.as_deref()) {
                    (Some(namespace), Some(playlist_id)) => {
                        store::playlist_remote_videos_set(namespace, playlist_id, &appended)
                    }
                    _ => false,
                }
            } else {
                false
            };
            if !persisted {
                // Any context/write failure disables eviction for the entire page. This
                // also prevents later account/locale changes from making new uncached
                // entries look backed just because an older page had been persisted.
                self.cache_ready = false;
            }
            let can_back = persisted;
            items.extend(appended.into_iter().map(|video| {
                if can_back { PlaylistVideoEntry::evicted(video) } else { PlaylistVideoEntry::new(video) }
            }));
        }
    }

    fn load_entry(entry: &mut PlaylistVideoEntry, source: &Source, namespace: Option<&str>) {
        if entry.resident.is_some() {
            return;
        }
        let restored = match source {
            Source::Local(id) => store::playlist_item(*id, &entry.id),
            Source::Remote(id) => namespace.and_then(|ns| store::playlist_remote_video_get(ns, id, &entry.id)),
        };
        if let Some(mut video) = restored {
            video.feedback_token = entry.feedback_token.clone();
            entry.resident = Some(Arc::new(video));
        }
    }

    /// Bulk actions use one backing query and a temporary queue; the page stays window-bounded.
    fn rehydrate_all(&self) -> Vec<VideoItem> {
        match &self.source {
            Source::Local(id) => store::playlist_items(*id),
            Source::Remote(playlist_id) => {
                let mut cached = self.remote_cache_namespace()
                    .map(|namespace| store::playlist_remote_videos_get(namespace, playlist_id))
                    .unwrap_or_default();
                self.videos.ready().map(|entries| {
                    entries.iter().map(|entry| {
                        let mut video = entry.resident.as_ref().map(|resident| resident.as_ref().clone())
                            .or_else(|| cached.remove(&entry.id))
                            .unwrap_or_else(|| entry.fallback_video());
                        // VideoItem intentionally omits this session-bound token from SQLite.
                        video.feedback_token = entry.feedback_token.clone();
                        video
                    }).collect()
                }).unwrap_or_default()
            }
        }
    }

    fn invalidate_remote_backing(&self, video_ids: &[String]) {
        let (Source::Remote(playlist_id), Some(namespace)) = (&self.source, self.remote_cache_namespace()) else {
            return;
        };
        store::playlist_remote_videos_remove(namespace, playlist_id, video_ids);
    }

    fn rebuild_resident_indices(&mut self) {
        self.resident_indices = self.videos.ready().map(|entries| {
            entries.iter().enumerate()
                .filter_map(|(index, entry)| entry.resident.is_some().then_some(index))
                .collect()
        }).unwrap_or_default();
    }

    fn maintain_resident_window(&mut self, visible: &[usize]) {
        let source = match &self.source {
            Source::Remote(id) => Source::Remote(id.clone()),
            Source::Local(id) => Source::Local(*id),
        };
        let namespace = self.remote_cache_namespace().map(str::to_owned);
        let has_backing = match &source {
            Source::Local(_) => true,
            Source::Remote(_) => namespace.is_some() && self.cache_ready,
        };
        let can_evict = playlist_can_evict(&source, has_backing, crate::incognito::active());
        let wanted: std::collections::HashSet<usize> = visible.iter().copied().collect();
        let previous = std::mem::take(&mut self.resident_indices);
        let mut next_resident_indices = std::collections::HashSet::new();

        if let Some(entries) = self.videos.ready_mut() {
            if !can_evict {
                // Incognito and unidentified account sessions preserve all-model residency.
                // Restore missing entries without reading or writing the remote persistent cache.
                let readable_namespace = if crate::incognito::active() { None } else { namespace.as_deref() };
                for entry in entries.iter_mut() {
                    Self::load_entry(entry, &source, readable_namespace);
                }
                next_resident_indices = entries.iter().enumerate()
                    .filter_map(|(index, entry)| entry.resident.is_some().then_some(index))
                    .collect();
            } else {
                for index in previous.difference(&wanted) {
                    if let Some(entry) = entries.get_mut(*index) {
                        entry.resident = None;
                    }
                }
                for index in previous.intersection(&wanted) {
                    if entries.get(*index).is_some_and(|entry| entry.resident.is_some()) {
                        next_resident_indices.insert(*index);
                    }
                }
                for index in wanted.difference(&previous) {
                    if let Some(entry) = entries.get_mut(*index) {
                        Self::load_entry(entry, &source, namespace.as_deref());
                        if entry.resident.is_some() {
                            next_resident_indices.insert(*index);
                        }
                    }
                }
            }
        }
        self.resident_indices = next_resident_indices;
    }

    /// Take ownership of the next continuation token, rejecting loops and page-limit overflow.
    fn take_continuation(&mut self) -> Option<String> {
        if self.pages_loaded >= innertube::MAX_PLAYLIST_PAGES {
            self.continuation = None;
            return None;
        }
        let token = self.continuation.clone()?;
        if token.is_empty() || !self.seen_continuations.insert(token.clone()) {
            self.continuation = None;
            return None;
        }
        self.pages_loaded += 1;
        Some(token)
    }

    /// Store a valid next token, unless it would create a continuation loop.
    fn advance_continuation(&mut self, next: Option<String>) {
        self.continuation = if self.pages_loaded >= innertube::MAX_PLAYLIST_PAGES {
            None
        } else {
            next.filter(|token| !token.is_empty() && !self.seen_continuations.contains(token))
        };
    }

    /// Make a failed request retryable without consuming the page budget.
    fn retry_continuation(&mut self, token: String) {
        self.seen_continuations.remove(&token);
        self.pages_loaded = self.pages_loaded.saturating_sub(1);
        self.continuation = Some(token);
    }

    /// Fetch exactly one continuation page. Further pages are requested only when
    /// the user approaches the end of the currently loaded list.
    fn start_loading_remaining(&mut self, cx: &mut Context<Self>) {
        if self.loading_more || self.continuation.is_none() {
            return;
        }
        let Some(token) = self.take_continuation() else { return };
        let authed = self.authed;
        self.load_serial += 1;
        let serial = self.load_serial;
        self.loading_more = true;
        self.load_failed = false;
        cx.spawn(async move |this, cx| {
            let request_token = token.clone();
            let res = blocking(move || innertube::playlist_continue(&request_token, authed)).await;
            let _ = this.update(cx, |this, cx| {
                if this.load_serial != serial {
                    return;
                }
                match res {
                    Ok((videos, next)) => {
                        this.append_videos(videos);
                        this.advance_continuation(next);
                        this.load_failed = false;
                    }
                    Err(_) => {
                        // Keep the current token retryable after a transient network error.
                        this.retry_continuation(token);
                        this.load_failed = true;
                    }
                }
                this.loading_more = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn is_watch_later(&self) -> bool {
        match &self.source {
            Source::Remote(id) => id == "WL",
            Source::Local(_) => self.protected && self.title == "Watch later",
        }
    }

    /// Like YouTube's "Remove watched videos": drops every video in the list that is in
    /// the watch history (the same "watched" as the feeds' Hide watched).
    fn remove_watched(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let authed = self.authed;
        let first = self.continuation.take();
        self.load_serial += 1;
        let serial = self.load_serial;
        self.loading_more = first.is_some();
        self.load_failed = false;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            // Append each continuation page immediately. This avoids retaining a second
            // Vec containing every full VideoItem until the entire playlist is fetched.
            let mut pager = innertube::PlaylistPager::new(first, innertube::MAX_PLAYLIST_PAGES);
            while let Some(tok) = pager.take_next() {
                match blocking(move || innertube::playlist_continue(&tok, authed)).await {
                    Ok((videos, next)) => {
                        pager.advance(next);
                        let keep_going = this.update(cx, |this, _cx| {
                            if this.load_serial != serial {
                                return false;
                            }
                            this.append_videos(videos);
                            true
                        }).unwrap_or(false);
                        if !keep_going {
                            return;
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = this.update_in(cx, |this, window, cx| {
                if this.load_serial != serial {
                    return;
                }
                this.loading_more = false;
                cx.notify();
                let watched: Vec<String> = this.videos.ready().map(|v| v.iter().filter(|v| is_watched(&v.id, cx)).map(|v| v.id.clone()).collect()).unwrap_or_default();
                if watched.is_empty() {
                    toast(cx, tf!("No watched videos in {0}", this.title));
                    return;
                }
                let n = watched.len();
                let body = if n == 1 {
                    tf!("The watched video will be removed from {0}.", this.title)
                } else {
                    tf!("{0} watched videos will be removed from {1}.", n, this.title)
                };
                let page = cx.entity().downgrade();
                confirm("Remove watched videos?", &body, "Remove", window, cx, move |_, cx| {
                    let ids = watched.clone();
                    let _ = page.update(cx, |this, cx| this.do_remove_watched(ids, cx));
                });
            });
        })
        .detach();
    }

    fn do_remove_watched(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let n = ids.len();
        let done = if n == 1 {
            t("Removed watched video").to_string()
        } else {
            tf!("Removed {0} watched videos", n)
        };
        match &self.source {
            Source::Local(lid) => {
                store::playlist_remove_many(*lid, &ids);
                self.reload_local();
                toast(cx, done);
                cx.notify();
            }
            Source::Remote(pid) => {
                let pid = pid.clone();
                cx.spawn(async move |this, cx| {
                    let (res, ids) = blocking(move || {
                        let result = crate::api::auth::remove_many_from_playlist(&pid, &ids);
                        (result, ids)
                    }).await;
                    let _ = this.update(cx, |this, cx| {
                        match res {
                            Ok(()) => {
                                this.invalidate_remote_backing(&ids);
                                let ids: std::collections::HashSet<String> = ids.into_iter().collect();
                                if let Some(v) = this.videos.ready_mut() {
                                    v.retain(|v| !ids.contains(&v.id));
                                }
                                this.rebuild_resident_indices();
                                // the whole list is loaded now, so its length is the count
                                this.count_text = None;
                                toast(cx, done);
                            }
                            Err(_) => toast(cx, t("Couldn't remove the watched videos on your YouTube account")),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    /// Takes one video out of the playlist: the local list, or the signed-in account's.
    fn remove_video(&mut self, video_id: String, cx: &mut Context<Self>) {
        match &self.source {
            Source::Local(lid) => {
                store::playlist_remove(*lid, &video_id);
                self.reload_local();
                toast(cx, t("Removed from playlist"));
                cx.notify();
            }
            Source::Remote(pid) => {
                let pid = pid.clone();
                cx.spawn(async move |this, cx| {
                    let ids = vec![video_id.clone()];
                    let res = blocking(move || crate::api::auth::remove_many_from_playlist(&pid, &ids)).await;
                    let _ = this.update(cx, |this, cx| {
                        match res {
                            Ok(()) => {
                                this.invalidate_remote_backing(std::slice::from_ref(&video_id));
                                if let Some(v) = this.videos.ready_mut() {
                                    v.retain(|v| v.id != video_id);
                                }
                                this.rebuild_resident_indices();
                                // with the whole list loaded its length is the count
                                if this.continuation.is_none() {
                                    this.count_text = None;
                                }
                                toast(cx, t("Removed from playlist"));
                            }
                            Err(_) => toast(cx, t("Couldn't remove the video from your YouTube playlist")),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    fn playlist_param(&self) -> String {
        match &self.source {
            Source::Remote(id) => id.clone(),
            Source::Local(id) => format!("local:{id}"),
        }
    }

    fn play(&mut self, shuffle: bool, start_idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let selected_id = self.videos.ready().and_then(|entries| entries.get(start_idx)).map(|entry| entry.id.clone());
        // The Player queue retains compact metadata whenever a safe backing source exists.
        // Only Incognito/cache-failure paths materialize the old full-model queue.
        let backing = if crate::incognito::active() {
            None
        } else {
            match &self.source {
                Source::Local(id) => Some(crate::player::controller::PlaylistQueueBacking::Local(*id)),
                Source::Remote(id) if self.cache_ready => self.remote_cache_namespace().map(|namespace| {
                    crate::player::controller::PlaylistQueueBacking::Remote {
                        playlist_id: id.clone(),
                        namespace: namespace.to_string(),
                        account_key: self.cache_account_key,
                        authed: self.authed,
                        region: self.cache_region.clone().unwrap_or_default(),
                        language: self.cache_language.clone().unwrap_or_default(),
                    }
                }),
                Source::Remote(_) => None,
            }
        };
        let mut q = if backing.is_some() {
            self.videos.ready().map(|entries| entries.iter().map(PlaylistVideoEntry::fallback_video).collect()).unwrap_or_default()
        } else {
            self.rehydrate_all()
        };
        if q.is_empty() {
            return;
        }
        let idx = if shuffle {
            0
        } else {
            let Some(selected_id) = selected_id else { return };
            let Some(index) = playlist_queue_index(&q, &selected_id) else { return };
            index
        };
        if shuffle {
            use rand::seq::SliceRandom;
            q.shuffle(&mut rand::rng());
        }
        let first = q[idx].id.clone();
        let continuation = self.continuation.clone();
        let authed = self.authed;
        if continuation.is_some() {
            // Hand off remaining pages to the player so both do not fetch in parallel.
            self.load_serial += 1;
            self.loading_more = false;
        }
        player(cx).update(cx, |p, cx| {
            p.set_playlist_queue(q, idx, continuation, authed, shuffle, backing, cx);
        });
        let list = if shuffle { None } else { Some(self.playlist_param()) };
        navigate(Route::Watch { id: first, playlist: list, start: None }, window, cx);
    }
}

impl Render for PlaylistPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(filter) = &self.filter {
            localize_placeholder(filter, "Search in playlist", window, cx);
        }
        let p = pal(cx);
        let has_more = self.continuation.is_some();
        if has_more && !self.loading_more && !self.load_failed && near_bottom(&self.scroll, 900.0) {
            cx.defer_in_entity(|this, cx| this.start_loading_remaining(cx));
        }
        let count_entries=self.videos.ready().map(|v|v.len()).unwrap_or(0);
        let thumb=self.videos.ready().and_then(|v|v.first()).map(|v|v.thumbnail.clone());
        let radius = rems(0.75 * thumbnail_corner_scale());
        let local_id = if let Source::Local(id) = self.source { Some(id) } else { None };
        let remote_info = self.info.clone();
        let saved = remote_info.as_ref().map(|i| store::is_playlist_saved(&i.id)).unwrap_or(false);
        let owner = self.owner.clone();
        let header = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_4()
            .w(px(360.))
            .p_6()
            .rounded_2xl()
            .bg(linear_gradient(180., linear_color_stop(p.hover, 0.), linear_color_stop(p.bg, 1.)))
            .child(
                div()
                    .w_full()
                    .h(px(176.))
                    .rounded(radius)
                    .overflow_hidden()
                    .bg(p.surface)
                    .when_some(thumb, |d, t| d.child(img(SharedString::from(t)).size_full().rounded(radius).object_fit(ObjectFit::Cover))),
            )
            .child(
                selectable_text(
                    "pl-title",
                    if self.protected || (local_id.is_none() && self.info.is_none()) {
                        t(&self.title).to_string()
                    } else {
                        self.title.clone()
                    },
                )
                .text_2xl()
                .font_weight(FontWeight::BOLD)
                .text_color(p.text),
            )
            .when_some(owner, |d, (name, cid)| {
                d.child(
                    div()
                        .id("pl-owner")
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .cursor_pointer()
                        .child(gpui_kit::base::SelectableText::new("pl-owner-name", if local_id.is_some() { t("You").to_string() } else { name }))
                        .on_click(move |_, window, cx| {
                            if has_text_selection(window, cx) {
                                return;
                            }
                            if let Some(c) = cid.clone() {
                                navigate(Route::Channel(c), window, cx)
                            }
                        }),
                )
            })
            .child({
                let total:u64=self.videos.ready().map(|v|v.iter().filter_map(|e|e.duration_secs).sum()).unwrap_or(0);
                let count=self.count_text.clone().unwrap_or_else(||tf!("{0} videos",count_entries));
                let dur = if total >= 3600 { tf!("{0} h {1} min", total / 3600, (total % 3600) / 60) } else if total > 0 { tf!("{0} min", total / 60) } else { String::new() };
                selectable_text("pl-meta", if dur.is_empty() { count } else { format!("{count}, {dur}") }).text_xs().text_color(p.text2)
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(icon_button("pl-dl", "download", cx).bg(p.chip).on_click(cx.listener(|this, _, _, cx| {
                        // Downloads need card identity and display metadata, not the
                        // full description/model payload. Avoid hydrating every playlist item
                        // from SQLite just to hand the list to the download manager.
                        let vids = this.videos.ready()
                            .map(|entries| entries.iter().map(PlaylistVideoEntry::fallback_video).collect())
                            .unwrap_or_default();
                        crate::downloads::start_many(vids, cx);
                    })))
                    .child(icon_button("pl-share", "share-2", cx).bg(p.chip).on_click(cx.listener(|this, _, _, cx| {
                        if let Source::Remote(id) = &this.source {
                            copy_to_clipboard(format!("https://www.youtube.com/playlist?list={id}"), cx);
                        }
                    })))
                    .when_some(remote_info, |d, info| {
                        d.child(
                            icon_button("pl-save", if saved { "bookmark-check" } else { "bookmark-plus" }, cx).bg(p.chip).on_click(move |_, _, cx| {
                                store::save_playlist(&info, !saved);
                                toast(cx, t(if saved { "Removed from library" } else { "Saved to library" }));
                                cx.refresh_windows();
                            }),
                        )
                    })
                    .when(self.is_watch_later(), |d| {
                        d.child(pill("pl-rm-watched", Some("list-x"), "Remove watched", cx).on_click(cx.listener(|this, _, window, cx| this.remove_watched(window, cx))))
                    })
                    .when_some(local_id.filter(|_| !self.protected), |d, id| {
                        d.child(icon_button("pl-rename", "pencil", cx).bg(p.chip).on_click(cx.listener(move |_, _, window, cx| {
                            prompt_text("Rename playlist", "Name", window, cx, move |name, _, cx| {
                                store::playlist_rename(id, &name);
                                cx.refresh_windows();
                            });
                        })))
                        .child(icon_button("pl-del", "trash-2", cx).bg(p.chip).on_click(move |_, window, cx| {
                            confirm("Delete playlist?", "This cannot be undone.", "Delete", window, cx, move |window, cx| {
                                store::playlist_delete(id);
                                navigate(Route::Library, window, cx);
                            });
                        }))
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        pill("pl-play", Some("play"), "Play all", cx)
                            .flex_1()
                            .justify_center()
                            .bg(p.chip_active_bg)
                            .text_color(p.chip_active_fg)
                            .on_click(cx.listener(|this, _, window, cx| this.play(false, 0, window, cx))),
                    )
                    .child(pill("pl-shuffle", Some("shuffle"), "Shuffle", cx).flex_1().justify_center().on_click(cx.listener(|this, _, window, cx| this.play(true, 0, window, cx)))),
            )
            .when_some(self.description.clone().filter(|d| !d.is_empty()), |d, desc| d.child(div().text_xs().text_color(p.text2).child(desc)));

        let list: AnyElement = match &self.videos {
            Load::Loading => spinner(cx).into_any_element(),
            Load::Error(e) => error_state(e, cx).into_any_element(),
            Load::Ready(v) if v.is_empty() => empty_state("list-video", "No videos in this playlist yet", "", cx).into_any_element(),
            Load::Ready(_) => {
                let shown = self.visible(cx);
                let sort = self.sort;
                let mut bar = div().flex().items_center().gap_2().pb_3().mb_1().border_b_1().border_color(p.border);
                if let Some(f) = &self.filter {
                    bar = bar.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .w(px(260.))
                            .px_3()
                            .h_8()
                            .rounded_full()
                            .bg(p.chip)
                            .child(icon("search").size_4().text_color(p.text2))
                            .child(div().flex_1().child(gpui_kit::component::input::Input::new(f).appearance(false).cleanable(true))),
                    );
                }
                for (k, label) in [(0u8, "Default"), (1, "Title"), (2, "Longest"), (3, "Shortest"), (4, "Channel")] {
                    bar = bar.child(chip(SharedString::from(format!("pl-sort-{k}")), t(label), sort == k, cx).on_click(cx.listener(move |this, _, _, cx| {
                        this.sort = k;
                        cx.notify();
                    })));
                }
                let mut col = div().flex().flex_col().flex_1().min_w_0().child(bar);
                if shown.is_empty() {
                    col = col.child(div().py_8().text_sm().text_color(p.text2).child(t("No videos match")));
                }
                // Keep the two-column page and its shared scroll handle, but construct
                // only the visible rows plus a bounded window on both sides.
                let account_favorites = matches!(&self.source, Source::Remote(id) if crate::ui::app::account_favorites_id(cx).as_ref() == Some(id));
                let editable = local_id.is_some() || self.authed || account_favorites;
                let in_watch_later = self.is_watch_later();
                let scroll_top: f32 = (-self.scroll.offset().y).into();
                let viewport_height: f32 = self.scroll.viewport_bounds().size.height.into();
                let range=playlist_virtual_range(shown.len(),scroll_top,viewport_height);
                let visible_indices:Vec<usize>=shown.iter().copied().skip(range.start).take(range.end-range.start).collect();
                self.maintain_resident_window(&visible_indices);
                if range.start > 0 {
                    col = col.child(div().h(px(PLAYLIST_ROW_HEIGHT * range.start as f32)));
                }
                for i in shown.iter().copied().take(range.end).skip(range.start) {
                    let Some(entry) = self.videos.ready().and_then(|entries| entries.get(i)) else { continue };
                    // A cache miss still renders a lightweight metadata-backed row. The
                    // fallback is temporary, not marked resident, so a later normal-mode
                    // render can restore the real full model from its backing store.
                    let fallback;
                    let v: Arc<VideoItem> = if let Some(video) = entry.resident.as_ref() {
                        Arc::clone(video)
                    } else {
                        fallback = entry.fallback_video();
                        Arc::new(fallback)
                    };
                    let extra = if editable {
                        let (page, rid) = (cx.entity().downgrade(), v.id.clone());
                        let label = if in_watch_later { "Remove from Watch later" } else { "Remove from playlist" };
                        MenuExtra {
                            items: vec![crate::ui::app::MenuItem::new("list-x", t(label), move |_, cx| {
                                let _ = page.update(cx, |this, cx| this.remove_video(rid.clone(), cx));
                            })],
                            replaces_watch_later: in_watch_later,
                        }
                    } else {
                        MenuExtra::default()
                    };
                    let row = div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().w_6().text_sm().text_color(p.text2).text_center().child((i + 1).to_string()))
                        .child(div().flex_1().min_w_0().child(compact_row_with_shared(
                            Arc::clone(&v),
                            false,
                            Some({
                                let entity = cx.entity().downgrade();
                                Arc::new(move |window: &mut Window, cx: &mut App| {
                                    if let Some(e) = entity.upgrade() {
                                        e.update(cx, |page, cx| page.play(false, i, window, cx));
                                    }
                                })
                            }),
                            extra,
                            cx,
                        )))
                        .when_some(local_id, |d, lid| {
                            let (a, b, c) = (v.id.clone(), v.id.clone(), v.id.clone());
                            d.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(icon_button(SharedString::from(format!("up-{i}")), "chevron-up", cx).size_7().on_click(cx.listener(move |this, _, _, cx| {
                                        store::playlist_move(lid, &a, -1);
                                        this.reload_local();
                                        cx.notify();
                                    })))
                                    .child(icon_button(SharedString::from(format!("dn-{i}")), "chevron-down", cx).size_7().on_click(cx.listener(move |this, _, _, cx| {
                                        store::playlist_move(lid, &b, 1);
                                        this.reload_local();
                                        cx.notify();
                                    }))),
                            )
                            .child(icon_button(SharedString::from(format!("rm-{i}")), "trash-2", cx).on_click(cx.listener(move |this, _, _, cx| {
                                store::playlist_remove(lid, &c);
                                this.reload_local();
                                cx.notify();
                            })))
                        });
                    col = col.child(div().w_full().h(px(PLAYLIST_ROW_HEIGHT)).flex().items_center().child(row));
                }
                if range.end < shown.len() {
                    col = col.child(div().h(px(PLAYLIST_ROW_HEIGHT * (shown.len() - range.end) as f32)));
                }
                if self.loading_more {
                    col = col.child(spinner(cx));
                } else if self.load_failed {
                    col = col.child(
                        pill("pl-retry", Some("refresh-cw"), "Retry", cx)
                            .on_click(cx.listener(|this, _, _, cx| this.start_loading_remaining(cx))),
                    );
                }
                col.into_any_element()
            }
        };
        page_scroll("pl-scroll", &self.scroll).child(div().flex().items_start().gap_6().px_6().pt_6().pb_24().child(header).child(list))
    }
}

// Compact playlist rows have a fixed 110px slot (94px thumbnail plus padding
// and breathing room), which makes spacer-based virtualization stable.
const PLAYLIST_ROW_HEIGHT: f32 = 110.0;
const PLAYLIST_TOOLBAR_HEIGHT: f32 = 49.0;
const PLAYLIST_OVERSCAN: usize = 18;
const PLAYLIST_MAX_RESIDENT_ROWS: usize = 50;

/// Return the two-sided window of playlist rows that should be constructed.
fn playlist_virtual_range(total: usize, scroll_top: f32, viewport_height: f32) -> std::ops::Range<usize> {
    if total == 0 {
        return 0..0;
    }
    let first_visible = ((scroll_top.max(0.0) - PLAYLIST_TOOLBAR_HEIGHT).max(0.0) / PLAYLIST_ROW_HEIGHT).floor() as usize;
    let visible_count = (viewport_height.max(0.0) / PLAYLIST_ROW_HEIGHT).ceil() as usize + 1;
    let visible_end = first_visible.saturating_add(visible_count).min(total);
    let visible_rows = visible_end.saturating_sub(first_visible);
    let mut start = first_visible.saturating_sub(PLAYLIST_OVERSCAN).min(total - 1);
    let mut end = visible_end.saturating_add(PLAYLIST_OVERSCAN).min(total);

    // Cap overscan on tall displays, but never omit rows that are actually visible.
    let window_limit = PLAYLIST_MAX_RESIDENT_ROWS.max(visible_rows);
    if end.saturating_sub(start) > window_limit {
        let spare = window_limit.saturating_sub(visible_rows);
        let before = spare / 2;
        start = first_visible.saturating_sub(before);
        end = start.saturating_add(window_limit).min(total);
        if end < visible_end {
            start = end.saturating_sub(visible_rows);
        }
    }
    start..end.max(start + 1)
}

fn playlist_cache_locale_matches(
    captured_region: &str,
    captured_language: &str,
    current_region: &str,
    current_language: &str,
) -> bool {
    captured_region == current_region && captured_language == current_language
}

fn playlist_can_evict(source: &Source, has_backing: bool, incognito: bool) -> bool {
    !incognito && (matches!(source, Source::Local(_)) || has_backing)
}

fn playlist_queue_index(queue: &[VideoItem], selected_id: &str) -> Option<usize> {
    queue.iter().position(|video| video.id == selected_id)
}

#[cfg(test)]
mod playlist_virtualization_tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn keeps_the_top_window_and_overscan() {
        let range = playlist_virtual_range(500, 0.0, 880.0);
        assert_eq!(range.start, 0);
        assert!(range.end <= 28);
        assert!(range.end >= 25);
    }

    #[::core::prelude::v1::test]
    fn releases_rows_far_above_the_viewport() {
        let range = playlist_virtual_range(500, 5_000.0, 880.0);
        assert!(range.start > 20);
        assert!(range.start < 30);
        assert!(range.end < 100);
    }

    #[::core::prelude::v1::test]
    fn clamps_the_window_at_the_playlist_end() {
        let range = playlist_virtual_range(30, 100_000.0, 880.0);
        assert!(range.start < 30);
        assert_eq!(range.end, 30);
    }

    #[::core::prelude::v1::test]
    fn short_playlists_render_all_rows() {
        assert_eq!(playlist_virtual_range(8, 0.0, 880.0), 0..8);
    }

    #[::core::prelude::v1::test]
    fn middle_window_is_bounded_to_about_fifty_rows() {
        let range = playlist_virtual_range(10_000, 55_000.0, 880.0);
        assert!(range.len() >= 40);
        assert!(range.len() <= 50);
        assert!(range.start > 400);
    }

    #[::core::prelude::v1::test]
    fn tall_viewports_keep_visible_rows_but_limit_overscan() {
        let range = playlist_virtual_range(10_000, 15_000.0, 2_200.0);
        assert!(range.len() <= PLAYLIST_MAX_RESIDENT_ROWS);
        let first = ((15_000.0 - PLAYLIST_TOOLBAR_HEIGHT) / PLAYLIST_ROW_HEIGHT).floor() as usize;
        let visible = (2_200.0 / PLAYLIST_ROW_HEIGHT).ceil() as usize + 1;
        assert!(range.start <= first);
        assert!(range.end >= first + visible);
    }

    #[::core::prelude::v1::test]
    fn fallback_video_keeps_playable_identity_and_visible_metadata() {
        let entry = PlaylistVideoEntry::new(VideoItem {
            id: "video-id".into(),
            title: "Title".into(),
            channel_name: "Channel".into(),
            thumbnail: "thumb".into(),
            duration_secs: Some(123),
            ..Default::default()
        });
        let fallback = entry.fallback_video();
        assert_eq!(fallback.id, "video-id");
        assert_eq!(fallback.title, "Title");
        assert_eq!(fallback.channel_name, "Channel");
        assert_eq!(fallback.thumbnail, "thumb");
        assert_eq!(fallback.duration_secs, Some(123));
    }

    #[::core::prelude::v1::test]
    fn a_remote_cache_is_disabled_when_region_or_language_changes() {
        assert!(playlist_cache_locale_matches("US", "en", "US", "en"));
        assert!(!playlist_cache_locale_matches("US", "en", "GB", "en"));
        assert!(!playlist_cache_locale_matches("US", "en", "US", "uk"));
    }

    #[::core::prelude::v1::test]
    fn incognito_never_evicts_models_without_an_ephemeral_backing_store() {
        let local = Source::Local(1);
        let remote = Source::Remote("PL-test".into());
        assert!(playlist_can_evict(&local, false, false));
        assert!(!playlist_can_evict(&local, false, true));
        assert!(!playlist_can_evict(&remote, false, false));
        assert!(playlist_can_evict(&remote, true, false));
        assert!(!playlist_can_evict(&remote, true, true));
    }

    #[::core::prelude::v1::test]
    fn queue_selection_uses_video_identity_not_compacted_index() {
        let queue = vec![
            VideoItem { id: "first".into(), ..Default::default() },
            VideoItem { id: "selected".into(), ..Default::default() },
            VideoItem { id: "last".into(), ..Default::default() },
        ];
        assert_eq!(playlist_queue_index(&queue, "selected"), Some(1));
        assert_eq!(playlist_queue_index(&queue, "missing"), None);
    }
}

#[cfg(test)]
mod lazy_playlist_paging_tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn continuation_advances_one_page_at_a_time() {
        let mut page = PlaylistPage::base(Source::Remote("PL-test".into()));
        page.continuation = Some("page-2".into());
        assert_eq!(page.take_continuation().as_deref(), Some("page-2"));
        assert_eq!(page.pages_loaded, 1);
        page.advance_continuation(Some("page-3".into()));
        assert_eq!(page.continuation.as_deref(), Some("page-3"));
    }

    #[::core::prelude::v1::test]
    fn repeated_and_empty_continuations_are_rejected() {
        let mut page = PlaylistPage::base(Source::Remote("PL-test".into()));
        page.continuation = Some("page-2".into());
        assert_eq!(page.take_continuation().as_deref(), Some("page-2"));
        page.advance_continuation(Some("page-2".into()));
        assert_eq!(page.continuation, None);
        page.continuation = Some(String::new());
        assert_eq!(page.take_continuation(), None);
    }

    #[::core::prelude::v1::test]
    fn failed_page_can_be_retried_without_consuming_the_page_limit() {
        let mut page = PlaylistPage::base(Source::Remote("PL-test".into()));
        page.continuation = Some("page-2".into());
        let token = page.take_continuation().unwrap();
        page.retry_continuation(token);
        assert_eq!(page.pages_loaded, 0);
        assert_eq!(page.take_continuation().as_deref(), Some("page-2"));
    }

    #[::core::prelude::v1::test]
    fn continuation_stops_at_the_page_limit() {
        let mut page = PlaylistPage::base(Source::Remote("PL-test".into()));
        page.pages_loaded = innertube::MAX_PLAYLIST_PAGES;
        page.continuation = Some("page-next".into());
        assert_eq!(page.take_continuation(), None);
        assert_eq!(page.continuation, None);
    }
}
