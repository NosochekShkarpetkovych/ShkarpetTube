use crate::api::types::*;
use crate::i18n::{t, tf};
use crate::store::{self, SubscriptionFilter as Kind};
use crate::ui::app::{MenuItem, Route, confirm, navigate, open_menu, prompt_text};
use crate::ui::cards::*;
use crate::ui::widgets::*;
use crate::ui::*;
use gpui_kit::component::input::{Input, InputState};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;


#[derive(Clone, Default)]
struct FeedSnapshot {
    videos: Arc<[FeedVideoMetadata]>,
    updated_at: Option<i64>,
}

struct AccountFeed {
    session: Arc<()>,
    account_key: u64,
    region: String,
    language: String,
    snapshot: FeedSnapshot,
    continuation: Option<String>,
}

const ACCOUNT_FEED_CACHE_VERSION: u8 = 4;
const ACCOUNT_FEED_CACHE_MAX_AGE_SECS: i64 = 3 * 24 * 3600;

/// A page at the metadata bound has no further continuation, including after restart.
fn account_feed_continuation(metadata_len: usize, continuation: Option<String>) -> Option<String> {
    if metadata_len < crate::feed::MAX_FEED_METADATA_ITEMS {
        continuation
    } else {
        None
    }
}

#[derive(serde::Deserialize)]
struct CachedAccountFeedHeader {
    version: u8,
    account_key: u64,
    region: String,
    language: String,
    updated_at: i64,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CachedAccountFeed {
    version: u8,
    account_key: u64,
    region: String,
    language: String,
    updated_at: i64,
    videos: Vec<FeedVideoMetadata>,
    continuation: Option<String>,
}

fn cached_account_feed_is_valid(
    cache: &CachedAccountFeed,
    account_key: u64,
    region: &str,
    language: &str,
    now: i64,
) -> bool {
    let age = now.saturating_sub(cache.updated_at);
    cache.version == ACCOUNT_FEED_CACHE_VERSION
        && cache.account_key == account_key
        && cache.region == region
        && cache.language == language
        && (0..=ACCOUNT_FEED_CACHE_MAX_AGE_SECS).contains(&age)
        && cache.videos.len() <= crate::feed::MAX_FEED_METADATA_ITEMS
        && (!cache.videos.is_empty() || cache.continuation.is_some())
}

fn load_account_feed(account_key: u64, session: Arc<()>) -> Option<AccountFeed> {
    if crate::incognito::active() {
        return None;
    }
    let settings = store::settings_snapshot();
    let key = format!("subscriptions_account_feed_{account_key}");
    let raw = store::kv_get(&key)?;
    // Reject pre-v4 snapshots before reading a potentially unbounded metadata Vec.
    let header: CachedAccountFeedHeader = serde_json::from_str(&raw).ok()?;
    let age = crate::api::json::now().saturating_sub(header.updated_at);
    if header.version != ACCOUNT_FEED_CACHE_VERSION
        || header.account_key != account_key
        || header.region != settings.region
        || header.language != settings.language
        || !(0..=ACCOUNT_FEED_CACHE_MAX_AGE_SECS).contains(&age)
    {
        return None;
    }
    let cache: CachedAccountFeed = serde_json::from_str(&raw).ok()?;
    if !cached_account_feed_is_valid(
        &cache,
        account_key,
        &settings.region,
        &settings.language,
        crate::api::json::now(),
    ) {
        return None;
    }
    let metadata_len = cache.videos.len();
    let continuation = account_feed_continuation(metadata_len, cache.continuation);
    Some(AccountFeed {
        session,
        account_key,
        region: cache.region,
        language: cache.language,
        snapshot: FeedSnapshot {
            videos: cache.videos.into(),
            updated_at: Some(cache.updated_at),
        },
        continuation,
    })
}

fn persist_account_feed(feed: &AccountFeed) {
    let videos = crate::feed::bounded_feed_metadata(feed.snapshot.videos.to_vec());
    let continuation = account_feed_continuation(videos.len(), feed.continuation.clone());
    let cache = CachedAccountFeed {
        version: ACCOUNT_FEED_CACHE_VERSION,
        account_key: feed.account_key,
        region: feed.region.clone(),
        language: feed.language.clone(),
        updated_at: feed.snapshot.updated_at.unwrap_or_else(crate::api::json::now),
        videos,
        continuation,
    };
    if let Ok(value) = serde_json::to_string(&cache) {
        store::kv_set(&format!("subscriptions_account_feed_{}", feed.account_key), &value);
    }
}

#[derive(Clone, PartialEq)]
enum SubscriptionRow {
    Heading(&'static str),
    Videos(Vec<usize>),
    End,
}

pub struct FeedPage {
    feed: FeedSnapshot,
    account_feed: Option<AccountFeed>,
    profile: Option<i64>,
    refreshing: bool,
    progress: Arc<(AtomicUsize, AtomicUsize)>,
    scroll: ListState,
    rows: Arc<Vec<SubscriptionRow>>,
    resident_cache: Arc<parking_lot::Mutex<store::FeedVideoResidentCache>>,
    row_width: Pixels,
    loading_older: bool,
}

impl FeedPage {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut s = Self {
            feed: FeedSnapshot::default(),
            account_feed: None,
            profile: None,
            refreshing: false,
            progress: Arc::new((AtomicUsize::new(0), AtomicUsize::new(0))),
            scroll: ListState::new(0, ListAlignment::Top, px(200.)),
            rows: Arc::new(Vec::new()),
            resident_cache: Arc::new(parking_lot::Mutex::new(store::FeedVideoResidentCache::default())),
            row_width: px(0.),
            loading_older: false,
        };
        s.load_cached();
        // Reuse a valid snapshot until the user explicitly refreshes it.
        // A network request is automatic only when this source has no usable cache yet.
        let needs_account_feed = crate::api::auth::signed_in() && s.account_feed.is_none();
        let needs_local_feed = !crate::api::auth::signed_in()
            && s.feed.updated_at.is_none()
            && !store::subscriptions().is_empty();
        if !crate::incognito::active() && (needs_account_feed || needs_local_feed) {
            s.refresh(cx);
        }
        s
    }

    fn filter(&self) -> Option<Vec<String>> {
        self.profile.and_then(|id| store::profiles().into_iter().find(|p| p.id == id).map(|p| p.channels))
    }

    fn load_cached(&mut self) {
        if crate::incognito::active() {
            self.resident_cache.lock().clear();
            self.account_feed = None;
            self.feed = FeedSnapshot::default();
            return;
        }
        if self.profile.is_none() {
            if let (Some(account_key), Some(session)) = (
                crate::api::auth::account_cache_key(),
                crate::api::auth::session_identity(),
            ) {
                let settings = store::settings_snapshot();
                let needs_reload = self.account_feed.as_ref().is_none_or(|feed| {
                    feed.account_key != account_key
                        || !Arc::ptr_eq(&feed.session, &session)
                        || feed.region != settings.region
                        || feed.language != settings.language
                });
                if needs_reload {
                    self.account_feed = load_account_feed(account_key, session);
                }
                if let Some(account_feed) = &self.account_feed {
                    self.feed = account_feed.snapshot.clone();
                    return;
                }
            } else {
                self.account_feed = None;
            }
        }
        let f = self.filter();
        let (videos, updated_at) = crate::feed::cached_feed_metadata(f.as_deref());
        self.feed = FeedSnapshot { videos: videos.into(), updated_at };
    }

    fn clear_stale_account_feed(&mut self) {
        let settings = store::settings_snapshot();
        let current = crate::api::auth::session_identity();
        let current_key = crate::api::auth::account_cache_key();
        let stale = self.account_feed.as_ref().is_some_and(|feed| {
            current_key != Some(feed.account_key)
                || current.as_ref().is_none_or(|session| !Arc::ptr_eq(session, &feed.session))
                || feed.region != settings.region
                || feed.language != settings.language
        });
        if stale {
            self.resident_cache.lock().clear();
            self.account_feed = None;
            if self.profile.is_none() {
                self.load_cached();
            }
        }
    }

    fn select_profile(&mut self, profile: Option<i64>, cx: &mut Context<Self>) {
        if self.profile == profile {
            return;
        }
        self.clear_stale_account_feed();
        self.resident_cache.lock().clear();
        self.profile = profile;
        self.load_cached();
        if profile.is_none() && self.account_feed.is_none() && crate::api::auth::signed_in() {
            self.refresh(cx);
        }
        cx.notify();
    }

    fn receive_feed(
        &mut self,
        profile: Option<i64>,
        snapshot: FeedSnapshot,
        session: Option<Arc<()>>,
        account_key: Option<u64>,
        region: String,
        language: String,
        continuation: Option<String>,
    ) {
        self.resident_cache.lock().clear();
        let videos = crate::feed::bounded_feed_metadata(snapshot.videos.to_vec());
        let continuation = account_feed_continuation(videos.len(), continuation);
        let snapshot = FeedSnapshot { videos: videos.into(), updated_at: snapshot.updated_at };
        if let (Some(session), Some(account_key)) = (session, account_key) {
            self.account_feed = Some(AccountFeed {
                session,
                account_key,
                region,
                language,
                snapshot: snapshot.clone(),
                continuation,
            });
        }
        if profile == self.profile {
            self.feed = match (&self.account_feed, profile) {
                (Some(feed), None) => feed.snapshot.clone(),
                _ => snapshot,
            };
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.refreshing || self.loading_older {
            return;
        }
        self.refreshing = true;
        self.progress.0.store(0, Ordering::SeqCst);
        let profile = self.profile;
        let filter = self.filter();
        let session = if profile.is_none() { crate::api::auth::session_identity() } else { None };
        let account_key = if profile.is_none() { crate::api::auth::account_cache_key() } else { None };
        let account = session.is_some() && account_key.is_some();
        let settings = store::settings_snapshot();
        let region = settings.region.clone();
        let language = settings.language.clone();
        self.progress.1.store(if account { 0 } else { store::subscriptions().len() }, Ordering::SeqCst);
        let prog = self.progress.clone();
        // UI ticker for progress
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
                let go = this
                    .update(cx, |t, cx| {
                        cx.notify();
                        t.refreshing
                    })
                    .unwrap_or(false);
                if !go {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let account_namespace = account_key.map(|key| store::feed_account_namespace(key, &region, &language));
            let (videos, failed, from_account, continuation) = blocking(move || {
                // Signed in: persist full models to SQLite and send compact metadata to the UI.
                if account {
                    if let Ok((mut full_videos, continuation)) = crate::api::auth::subscriptions_videos(4) {
                        if !full_videos.is_empty() || continuation.is_some() {
                            crate::feed::sort_feed(&mut full_videos);
                            if let Some(namespace) = account_namespace.as_deref() {
                                let _ = store::feed_video_cache_put(namespace, &full_videos);
                            }
                            let metadata = crate::feed::bounded_feed_metadata(
                                full_videos.iter().map(FeedVideoMetadata::from_video).collect()
                            );
                            let continuation = account_feed_continuation(metadata.len(), continuation);
                            return (metadata, 0, true, continuation);
                        }
                    }
                }
                let (videos, failed) = crate::feed::refresh_metadata(filter, move |done, total| {
                    prog.0.store(done, Ordering::SeqCst);
                    prog.1.store(total, Ordering::SeqCst);
                });
                (videos, failed, false, None)
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.refreshing = false;
                this.clear_stale_account_feed();
                let current_settings = store::settings_snapshot();
                let config_matches = current_settings.region == region && current_settings.language == language;
                let account_session = session.filter(|session| {
                    config_matches
                        && crate::api::auth::session_identity().is_some_and(|current| Arc::ptr_eq(session, &current))
                });
                let active_account_key = account_key.filter(|key| {
                    config_matches && crate::api::auth::account_cache_key() == Some(*key)
                });
                if !from_account || (account_session.is_some() && active_account_key.is_some()) {
                    let snapshot = FeedSnapshot {
                        videos: videos.into(),
                        updated_at: Some(crate::api::json::now()),
                    };
                    this.receive_feed(
                        profile,
                        snapshot,
                        if from_account { account_session } else { None },
                        if from_account { active_account_key } else { None },
                        region.clone(),
                        language.clone(),
                        continuation,
                    );
                    if from_account {
                        if let Some(feed) = &this.account_feed {
                            persist_account_feed(feed);
                        }
                    }
                }
                if profile.is_some() && this.profile.is_none() && this.account_feed.is_none() && crate::api::auth::signed_in() {
                    this.refresh(cx);
                }
                if failed > 0 && profile == this.profile {
                    toast(cx, tf!("{0} channels could not be refreshed", failed));
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn load_older(&mut self, cx: &mut Context<Self>) {
        let Some(feed) = self.account_feed.as_ref() else { return };
        let Some(token) = feed.continuation.clone() else { return };
        if self.profile.is_some() || self.refreshing || self.loading_older {
            return;
        }
        let session = feed.session.clone();
        self.loading_older = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let request = token.clone();
            let result = blocking(move || crate::api::auth::browse_continue(&request)).await;
            let _ = this.update(cx, |this, cx| {
                this.loading_older = false;
                cx.notify();
                this.clear_stale_account_feed();
                let Some(feed) = this.account_feed.as_mut().filter(|feed| {
                    Arc::ptr_eq(&feed.session, &session) && feed.continuation.as_deref() == Some(token.as_str())
                }) else { return };
                match result {
                    Ok(page) => {
                        let next_continuation = page.continuation;
                        let full_videos: Vec<VideoItem> = page.items.into_iter().filter_map(|item| match item {
                            Item::Video(video) => Some(video),
                            _ => None,
                        }).collect();
                        let namespace = store::feed_account_namespace(feed.account_key, &feed.region, &feed.language);
                        let _ = store::feed_video_cache_put(&namespace, &full_videos);
                        let mut metadata = feed.snapshot.videos.to_vec();
                        let mut seen: std::collections::HashSet<_> = metadata.iter().map(|video| video.id.clone()).collect();
                        metadata.extend(full_videos.iter()
                            .filter(|video| seen.insert(video.id.clone()))
                            .map(FeedVideoMetadata::from_video));
                        let metadata = crate::feed::bounded_feed_metadata(metadata);
                        let continuation = account_feed_continuation(
                            metadata.len(),
                            next_continuation.filter(|next| next != &token)
                        );
                        feed.snapshot.videos = metadata.into();
                        feed.continuation = continuation;
                        persist_account_feed(feed);
                        if this.profile.is_none() {
                            this.feed = feed.snapshot.clone();
                        }
                    }
                    Err(error) => toast(cx, friendly_error(&error.to_string())),
                }
            });
        }).detach();
    }

    fn update_rows(&mut self, rows: Vec<SubscriptionRow>, width: Pixels, window: &mut Window, cx: &Context<Self>) {
        if self.rows.as_ref() == &rows && self.row_width == width {
            return;
        }
        let old = self.rows.len();
        let new = rows.len();
        let shared = old.min(new);
        if old != new {
            self.scroll.splice(shared..old, new - shared);
        }
        if self.row_width != width {
            self.scroll.remeasure();
        } else if let Some(first) = self.rows.iter().zip(&rows).position(|(old, new)| old != new) {
            self.scroll.remeasure_items(first..shared);
        }
        self.rows = Arc::new(rows);
        self.row_width = width;
        let estimate = width * (9. / 16.) + window.rem_size() * 7.0 + grid_row_gap();
        let state = self.scroll.clone();
        let entity = cx.entity_id();
        window.on_next_frame(move |_, cx| {
            state.with_uniform_item_height(estimate);
            cx.notify(entity);
        });
    }
}

impl Render for FeedPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if crate::incognito::active() {
            self.resident_cache.lock().clear();
            return incognito_state("Subscriptions are hidden while Incognito is on.", cx).into_any_element();
        }
        self.clear_stale_account_feed();
        let p = pal(cx);
        let s = store::settings_snapshot();
        let width = content_width(cx);
        let kind = if s.hide_shorts && s.subscription_filter == Kind::Shorts { Kind::All } else { s.subscription_filter };
        let min_width = if kind == Kind::Shorts { 200.0 } else { 300.0 };
        let (columns, card_w) = grid_columns(width, min_width, window.rem_size());
        if store::subscriptions().is_empty() && !crate::api::auth::signed_in() {
            return div().size_full().p_6().child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(empty_state("tv", "No subscriptions yet", "", cx))
                        .child(
                            div()
                                .flex()
                                .gap_3()
                                .child(pill("go-signin", Some("circle-user"), "Sign in", cx).on_click(|_, window, cx| crate::ui::app::open_sign_in(window, cx)))
                                .child(pill("go-import", Some("upload"), "Import subscriptions", cx).on_click(|_, window, cx| navigate(Route::Settings, window, cx))),
                        ),
                )
                .into_any_element();
        }
        let profiles = store::profiles();
        let mut bar = div().flex().items_center().gap_2().flex_wrap().child(chip("pf-all", t("All channels"), self.profile.is_none(), cx).on_click(cx.listener(|t, _, _, cx| {
            t.select_profile(None, cx);
        })));
        for pr in &profiles {
            let id = pr.id;
            bar = bar.child(chip(SharedString::from(format!("pf-{id}")), pr.name.clone(), self.profile == Some(id), cx).on_click(cx.listener(move |t, _, _, cx| {
                t.select_profile(Some(id), cx);
            })));
        }
        bar = bar.child(div().w(px(1.)).h_6().bg(p.border).mx_2());
        for (k, l) in [(Kind::All, "All"), (Kind::Videos, "Videos"), (Kind::Shorts, "Shorts"), (Kind::Live, "Live")] {
            if k == Kind::Shorts && s.hide_shorts {
                continue;
            }
            bar = bar.child(chip(SharedString::from(format!("k-{l}")), t(l), kind == k, cx).on_click(cx.listener(move |_, _, _, cx| {
                store::update_settings(|s| s.subscription_filter = k);
                cx.notify();
            })));
        }
        let (done, total) = (self.progress.0.load(Ordering::SeqCst), self.progress.1.load(Ordering::SeqCst));
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .pb_4()
            .child(bar)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .when_some(self.feed.updated_at.filter(|_| !self.refreshing), |d, t| d.child(div().text_xs().text_color(p.text2).child(tf!("Updated {0}", crate::api::json::relative_from_ts(t)))))
                    .when(self.refreshing, |d| d.child(div().text_xs().text_color(p.text2).child(if total == 0 { t("Refreshing…").to_string() } else { tf!("Refreshing {0}/{1}…", done, total) })))
                    .child(
                        pill("hide-watched", Some(if s.hide_watched_in_feed { "eye-off" } else { "eye" }), if s.hide_watched_in_feed { "Watched hidden" } else { "Hide watched" }, cx).on_click(|_, _, cx| {
                            store::update_settings(|s| s.hide_watched_in_feed ^= true);
                            cx.refresh_windows();
                        }),
                    )
                    .child(pill("refresh", Some("refresh-cw"), "Refresh", cx).on_click(cx.listener(|t, _, _, cx| t.refresh(cx))))
                    .child(pill("manage", Some("users"), "Manage", cx).on_click(|_, window, cx| navigate(Route::Channels, window, cx))),
            );
        let videos = self.feed.videos.clone();
        let filtered = videos.iter().enumerate()
            .filter(|(_, v)| !store::is_filtered_metadata(v, &s))
            .filter(|(_, v)| !(s.hide_watched_in_feed && is_watched(&v.id, cx)))
            .filter(|(_, v)| match kind {
                Kind::All => true,
                Kind::Videos => !v.is_short && !v.is_live,
                Kind::Shorts => v.is_short,
                Kind::Live => v.is_live || v.is_upcoming,
            });
        let rows = subscription_rows(filtered, columns, s.feed_group_by_day && kind != Kind::Shorts, crate::api::json::now());
        self.update_rows(rows, card_w, window, cx);

        let can_load_older = self.profile.is_none()
            && self.account_feed.as_ref().is_some_and(|feed| feed.continuation.is_some());
        let mut display_rows = self.rows.as_ref().clone();
        let show_end_note = !can_load_older && !self.refreshing && !display_rows.is_empty();
        if show_end_note {
            display_rows.push(SubscriptionRow::End);
        }
        let rows = Arc::new(display_rows);
        let resident_cache = self.resident_cache.clone();
        let account_namespace = if self.profile.is_none() {
            self.account_feed.as_ref().map(|feed| store::feed_account_namespace(feed.account_key, &feed.region, &feed.language))
        } else {
            None
        };
        let body = if rows.is_empty() {
            if self.refreshing {
                spinner(cx).into_any_element()
            } else if kind == Kind::Shorts && !s.feed_include_shorts && (self.profile.is_some() || self.account_feed.is_none()) {
                // Shorts are only fetched when the feed includes them (#275): say so
                // instead of a bare "No videos", and offer to turn them on
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .child(empty_state("zap", "No videos", "", cx))
                    .child(pill("include-shorts", Some("zap"), "Include Shorts in feed", cx).on_click(cx.listener(|this, _, _, cx| {
                        store::update_settings(|s| s.feed_include_shorts = true);
                        this.refresh(cx);
                        cx.notify();
                    })))
                    .into_any_element()
            } else {
                empty_state("inbox", "No videos", "", cx).into_any_element()
            }
        } else {
            list(self.scroll.clone(), move |index, _, cx| {
                match &rows[index] {
                    SubscriptionRow::Heading(label) => div().pb_4().pt_2().child(section_title(t(label), cx)).into_any_element(),
                    SubscriptionRow::Videos(indices) => {
                        let cards = indices.iter().map(|&index| {
                            let metadata = &videos[index];
                            let channel_namespace = metadata.channel_id.as_deref().map(store::feed_channel_namespace);
                            let namespace = account_namespace.as_deref().map(str::to_owned).or(channel_namespace);
                            let restored = namespace.as_deref()
                                .and_then(|namespace| resident_cache.lock().get_with_feedback_token(
                                    namespace, &metadata.id, metadata.feedback_token.as_deref()
                                ));
                            let video = restored.unwrap_or_else(|| Arc::new(metadata.clone().into_video()));
                            if kind == Kind::Shorts {
                                shorts_card(&video, card_w, cx)
                            } else {
                                video_card(&video, card_w, true, cx)
                            }
                        }).collect();
                        grid(cards, width).flex_nowrap().pb(grid_row_gap()).into_any_element()
                    }
                    SubscriptionRow::End => end_of_feed_note(cx),
                }
            }).absolute().inset_0().px_6().into_any_element()
        };
        div().size_full().flex().flex_col()
            .child(div().flex_none().px_6().pt_4().child(header))
            .child(div().relative().min_h_0().flex_1().child(scroll_viewport("feed-scroll", &self.scroll, body, window, cx)))
            .when(can_load_older, |page| {
                let loading = self.loading_older || self.refreshing;
                page.child(div().flex_none().flex().justify_center().p_3().child(
                    pill("load-older-subscriptions", Some("arrow-down"), if loading { "Refreshing…" } else { "Load older videos" }, cx)
                        .when(!loading, |d| d.on_click(cx.listener(|this, _, _, cx| this.load_older(cx)))),
                ))
            })
            .into_any_element()
    }
}

fn subscription_rows<'a>(
    videos: impl Iterator<Item = (usize, &'a FeedVideoMetadata)>,
    columns: usize,
    grouped: bool,
    now: i64,
) -> Vec<SubscriptionRow> {
    let mut rows = Vec::new();
    let mut last_heading = None;
    for (index, video) in videos {
        if grouped {
            let elapsed = video.published_ts.map(|ts| now.saturating_sub(ts)).unwrap_or(i64::MAX);
            let heading = match elapsed {
                d if d < 86400 => "Today",
                d if d < 2 * 86400 => "Yesterday",
                d if d < 7 * 86400 => "This week",
                d if d < 30 * 86400 => "This month",
                _ => "Older",
            };
            if last_heading != Some(heading) {
                rows.push(SubscriptionRow::Heading(heading));
                last_heading = Some(heading);
            }
        }
        match rows.last_mut() {
            Some(SubscriptionRow::Videos(indices)) if indices.len() < columns => indices.push(index),
            _ => rows.push(SubscriptionRow::Videos(vec![index])),
        }
    }
    rows
}

#[cfg(test)]
mod feed_selection_tests {
    use super::*;

    fn feed(id: &str) -> FeedSnapshot {
        FeedSnapshot {
            videos: vec![FeedVideoMetadata { id: id.to_string(), ..Default::default() }].into(),
            updated_at: Some(1),
        }
    }

    #[::core::prelude::v1::test]
    fn account_feed_survives_profile_switches_and_local_fallback() {
        let mut page = FeedPage {
            feed: feed("filtered"),
            account_feed: None,
            profile: Some(1),
            refreshing: false,
            progress: Arc::new((AtomicUsize::new(0), AtomicUsize::new(0))),
            scroll: ListState::new(0, ListAlignment::Top, px(200.)),
            rows: Arc::new(Vec::new()),
            resident_cache: Arc::new(parking_lot::Mutex::new(store::FeedVideoResidentCache::default())),
            row_width: px(0.),
            loading_older: false,
        };

        page.receive_feed(None, feed("account"), Some(Arc::new(())), Some(7), "US".into(), "en".into(), Some("cursor".into()));
        assert_eq!(page.feed.videos[0].id, "filtered");

        page.profile = None;
        let account_snapshot = page.account_feed.as_ref().unwrap().snapshot.clone();
        page.feed = account_snapshot;
        assert_eq!(page.feed.videos[0].id, "account");

        page.receive_feed(Some(1), feed("late-filtered"), None, None, "US".into(), "en".into(), None);
        page.receive_feed(None, FeedSnapshot::default(), None, None, "US".into(), "en".into(), None);
        assert_eq!(page.feed.videos[0].id, "account");
        assert_eq!(page.account_feed.as_ref().unwrap().continuation.as_deref(), Some("cursor"));
    }

    #[::core::prelude::v1::test]
    fn account_feed_metadata_keeps_rows_past_the_stage_one_full_model_cap() {
        let metadata: Vec<_> = (0..crate::feed::MAX_FEED_ITEMS + 20)
            .map(|index| FeedVideoMetadata {
                id: format!("account-{index}"),
                published_ts: Some(index as i64),
                ..Default::default()
            })
            .collect();
        let bounded = crate::feed::bounded_feed_metadata(metadata);
        assert_eq!(bounded.len(), crate::feed::MAX_FEED_ITEMS + 20);
        assert_eq!(bounded.first().and_then(|video| video.published_ts), Some((crate::feed::MAX_FEED_ITEMS + 19) as i64));
    }

    #[::core::prelude::v1::test]
    fn account_feed_metadata_obeys_the_global_page_bound() {
        let metadata: Vec<_> = (0..crate::feed::MAX_FEED_METADATA_ITEMS + 10)
            .map(|index| FeedVideoMetadata {
                id: format!("account-{index}"),
                published_ts: Some(index as i64),
                ..Default::default()
            })
            .collect();
        let bounded = crate::feed::bounded_feed_metadata(metadata);
        assert_eq!(bounded.len(), crate::feed::MAX_FEED_METADATA_ITEMS);
        assert_eq!(bounded.first().and_then(|video| video.published_ts), Some((crate::feed::MAX_FEED_METADATA_ITEMS + 9) as i64));
    }

    #[::core::prelude::v1::test]
    fn account_feed_continuation_stops_exactly_at_the_metadata_cap() {
        let below = account_feed_continuation(
            crate::feed::MAX_FEED_METADATA_ITEMS - 1,
            Some("cursor".into())
        );
        assert_eq!(below.as_deref(), Some("cursor"));
        assert_eq!(
            account_feed_continuation(crate::feed::MAX_FEED_METADATA_ITEMS, Some("cursor".into())),
            None
        );
        assert_eq!(
            account_feed_continuation(crate::feed::MAX_FEED_METADATA_ITEMS + 1, Some("cursor".into())),
            None
        );
        assert_eq!(account_feed_continuation(0, None), None);
    }

    #[::core::prelude::v1::test]
    fn account_feed_cache_is_scoped_by_account_region_and_language() {
        let cache = CachedAccountFeed {
            version: ACCOUNT_FEED_CACHE_VERSION,
            account_key: 7,
            region: "US".into(),
            language: "en".into(),
            updated_at: 1_800_000_000,
            videos: vec![FeedVideoMetadata { id: "video".into(), ..Default::default() }],
            continuation: Some("cursor".into()),
        };
        assert!(cached_account_feed_is_valid(&cache, 7, "US", "en", 1_800_000_001));
        assert!(!cached_account_feed_is_valid(&cache, 8, "US", "en", 1_800_000_001));
        assert!(!cached_account_feed_is_valid(&cache, 7, "GB", "en", 1_800_000_001));
        assert!(!cached_account_feed_is_valid(&cache, 7, "US", "uk", 1_800_000_001));
        assert!(!cached_account_feed_is_valid(&cache, 7, "US", "en", 1_800_000_000 + ACCOUNT_FEED_CACHE_MAX_AGE_SECS + 1));
        assert!(!cached_account_feed_is_valid(&cache, 7, "US", "en", 1_799_999_999));
    }

    #[::core::prelude::v1::test]
    fn older_feed_stays_virtualized_by_rows_in_both_layouts() {
        let videos: Vec<_> = (0..400).map(|i| FeedVideoMetadata {
            id: format!("video-{i}"),
            published_ts: Some(-(i as i64) * 3600),
            ..Default::default()
        }).collect();
        let flat = subscription_rows(videos.iter().enumerate(), 5, false, 0);
        assert_eq!(flat.len(), 80);
        let grouped = subscription_rows(videos.iter().enumerate(), 5, true, 0);
        assert!(matches!(grouped.first(), Some(SubscriptionRow::Heading("Today"))));
        assert_eq!(grouped.iter().filter_map(|row| match row {
            SubscriptionRow::Videos(indices) => Some(indices.len()),
            SubscriptionRow::Heading(_) | SubscriptionRow::End => None,
        }).sum::<usize>(), 400);
    }
}

// ───────────────────────── manage channels & profiles ─────────────────────────

pub struct ChannelsPage {
    filter: Entity<InputState>,
    scroll: ScrollHandle,
    profile: Option<i64>,
}

impl ChannelsPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(t("Filter channels")));
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        Self { filter, scroll: ScrollHandle::new(), profile: None }
    }
}

impl Render for ChannelsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if crate::incognito::active() {
            return incognito_state("Subscriptions are hidden while Incognito is on.", cx).into_any_element();
        }
        localize_placeholder(&self.filter, "Filter channels", window, cx);
        let p = pal(cx);
        let q = self.filter.read(cx).value().to_lowercase();
        let subs: Vec<store::Subscription> = store::subscriptions().into_iter().filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q)).collect();
        let profiles = store::profiles();
        let cur_profile = self.profile.and_then(|id| profiles.iter().find(|p| p.id == id).cloned());
        let mut pbar = div().flex().items_center().gap_2().flex_wrap().child(chip("mp-none", t("All"), self.profile.is_none(), cx).on_click(cx.listener(|t, _, _, cx| {
            t.profile = None;
            cx.notify();
        })));
        for pr in &profiles {
            let id = pr.id;
            pbar = pbar.child(
                chip(SharedString::from(format!("mp-{id}")), format!("{} ({})", pr.name, pr.channels.len()), self.profile == Some(id), cx).on_click(cx.listener(move |t, _, _, cx| {
                    t.profile = Some(id);
                    cx.notify();
                })),
            );
        }
        pbar = pbar
            .child(pill("mp-new", Some("plus"), "New profile", cx).on_click(|_, window, cx| {
                prompt_text("New profile", "Profile name (e.g. Music, Tech)", window, cx, |name, _, cx| {
                    let colors = [0x3ea6ff, 0xff4e45, 0x2ba640, 0xffa000, 0xab47bc, 0x26c6da];
                    let c = colors[store::profiles().len() % colors.len()];
                    store::create_profile(&name, c);
                    cx.refresh_windows();
                });
            }))
            .when_some(self.profile, |d, id| {
                d.child(pill("mp-del", Some("trash-2"), "Delete profile", cx).on_click(cx.listener(move |t, _, window, cx| {
                    let ent = cx.entity().downgrade();
                    confirm("Delete profile?", "Channels stay subscribed.", "Delete", window, cx, move |_, cx| {
                        store::delete_profile(id);
                        if let Some(e) = ent.upgrade() {
                            e.update(cx, |t, cx| {
                                t.profile = None;
                                cx.notify();
                            });
                        }
                    });
                    let _ = t;
                })))
            });
        let mut list = div().flex().flex_col().gap_1();
        for s in &subs {
            let cid = s.channel_id.clone();
            let cid2 = s.channel_id.clone();
            let name = s.name.clone();
            let in_profile = cur_profile.as_ref().map(|pr| pr.channels.contains(&s.channel_id));
            let pid = self.profile;
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .hover(move |st| st.bg(p.surface))
                    .child(avatar(s.avatar.as_deref(), px(48.), &s.name, cx))
                    .child(
                        div()
                            .id(SharedString::from(format!("mc-{}", s.channel_id)))
                            .flex_1()
                            .text_base()
                            .text_color(p.text)
                            .cursor_pointer()
                            .child(s.name.clone())
                            .on_click(move |_, window, cx| navigate(Route::Channel(cid.clone()), window, cx)),
                    )
                    .when_some(in_profile.zip(pid), |d, (inp, pid)| {
                        let cid3 = s.channel_id.clone();
                        d.child(
                            pill(SharedString::from(format!("mpt-{}", s.channel_id)), Some(if inp { "square-check" } else { "square" }), "In profile", cx).on_click(move |_, _, cx| {
                                store::set_profile_channel(pid, &cid3, !inp);
                                cx.refresh_windows();
                            }),
                        )
                    })
                    .child(
                        icon_button(SharedString::from(format!("mpm-{}", s.channel_id)), "ellipsis-vertical", cx).on_click(move |ev, window, cx| {
                            let mut items = Vec::new();
                            for pr in store::profiles() {
                                let member = pr.channels.contains(&cid2);
                                let c = cid2.clone();
                                items.push(MenuItem::new(if member { "square-check" } else { "square" }, tf!("Profile: {0}", pr.name), move |_, cx| {
                                    store::set_profile_channel(pr.id, &c, !member);
                                    cx.refresh_windows();
                                }));
                            }
                            let c = cid2.clone();
                            let n = name.clone();
                            items.push(MenuItem::new("user-minus", t("Unsubscribe"), move |_, cx| {
                                store::unsubscribe(&c);
                                crate::ui::cards::sync_subscription(c.clone(), false, cx);
                                toast(cx, tf!("Unsubscribed from {0}", n));
                                cx.refresh_windows();
                            }));
                            open_menu(ev.position(), items, window, cx);
                        }),
                    ),
            );
        }
        page_scroll("chans-scroll", &self.scroll).child(
            div().flex().justify_center().px_6().pt_6().pb_24().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w(px(900.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(section_title(tf!("Subscriptions ({0})", store::subscriptions().len()), cx))
                            .child(div().w(px(260.)).px_3().py_1().rounded_full().border_1().border_color(p.border).child(Input::new(&self.filter).appearance(false).cleanable(true))),
                    )
                    .child(pbar)
                    .child(list),
            ),
        )
        .into_any_element()
    }
}
