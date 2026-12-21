use super::watch_related_cache;
use crate::api::innertube;
use crate::i18n::{t as translate, tf};
use crate::api::json::compact_number;
use crate::api::services::{self, Votes};
use crate::api::types::*;
use crate::player::controller::{Player, PlayerEvent, player};
use crate::store;
use crate::ui::app::{Route, UiState, navigate, open_in_new_tab, open_menu, toggle_quick_comments_menu};
use crate::ui::cards::*;
use crate::ui::widgets::*;
use crate::ui::*;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use rand::Rng;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// Live chat of a running stream, polled while the page is open.
struct LiveChat {
    messages: Vec<ChatMessage>,
    error: Option<String>,
    /// "Top chat" (YouTube's filtered view) or every message
    top: bool,
    hidden: bool,
    /// bumped to stop the running poll loop when switching views
    generation: u64,
    sending: bool,
    input: Entity<InputState>,
    scroll: ScrollHandle,
    _input_sub: Subscription,
}

const CHAT_KEEP: usize = 250;
const WATCH_COMMENTS_KEEP: usize = 400;
const REPLY_THREAD_LIMIT: usize = 20;
const REPLIES_PER_THREAD_LIMIT: usize = 100;
/// Prevent long Watch sessions from retaining an unbounded Up Next list.
const RELATED_KEEP: usize = 500;
const WATCH_WARM_TTL: Duration = Duration::from_secs(60);
const WATCH_WARM_ENTRIES: usize = 4;
const WATCH_WARM_COMMENTS: usize = 80;
const WATCH_WARM_COMMENT_CHARS: usize = 2_000;

#[derive(Clone)]
struct WatchWarmSnapshot {
    info: WatchInfo,
    comments: Option<CommentPage>,
    votes: Option<Votes>,
    translated_comments: HashMap<String, String>,
    show_original_comments: HashSet<String>,
}

struct WatchWarmEntry {
    key: String,
    saved_at: Instant,
    snapshot: WatchWarmSnapshot,
}

static WATCH_WARM_CACHE: OnceLock<parking_lot::Mutex<VecDeque<WatchWarmEntry>>> = OnceLock::new();
static WATCH_WARM_CLEANER: OnceLock<()> = OnceLock::new();

fn watch_warm_cache() -> &'static parking_lot::Mutex<VecDeque<WatchWarmEntry>> {
    let cache = WATCH_WARM_CACHE.get_or_init(|| parking_lot::Mutex::new(VecDeque::new()));
    WATCH_WARM_CLEANER.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("watch-cache-expiry".into())
            .spawn(|| loop {
                std::thread::sleep(Duration::from_secs(5));
                if let Some(cache) = WATCH_WARM_CACHE.get() {
                    let now = Instant::now();
                    cache.lock().retain(|entry| watch_warm_is_fresh(entry.saved_at, now));
                }
            });
    });
    cache
}

fn watch_warm_is_fresh(saved_at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(saved_at) < WATCH_WARM_TTL
}

fn watch_warm_key(identity: &str, video_id: &str, playlist_id: Option<&str>) -> String {
    format!("{identity}:{video_id}:{}", playlist_id.unwrap_or_default())
}

fn load_watch_warm_snapshot(
    identity: Option<&str>,
    video_id: &str,
    playlist_id: Option<&str>,
) -> Option<WatchWarmSnapshot> {
    let key = watch_warm_key(identity?, video_id, playlist_id);
    let mut cache = watch_warm_cache().lock();
    let now = Instant::now();
    cache.retain(|entry| watch_warm_is_fresh(entry.saved_at, now));
    let index = cache.iter().position(|entry| entry.key == key)?;
    let entry = cache.remove(index)?;
    let snapshot = entry.snapshot.clone();
    cache.push_front(entry);
    Some(snapshot)
}

fn compact_watch_warm_snapshot(page: &WatchPage) -> Option<(String, WatchWarmSnapshot)> {
    let identity = page.cache_identity.as_deref()?;
    if watch_related_cache::identity_key().as_deref() != Some(identity) {
        return None;
    }
    let key = watch_warm_key(identity, &page.id, page.playlist_id.as_deref());
    let mut info = page.info.ready()?.clone();
    // Up Next already has its own 48-entry / 500-row persistent cache.
    // Keeping a second copy here would defeat that memory bound.
    info.related.clear();
    info.related_continuation = None;
    if let Some(playlist) = info.playlist.as_mut() {
        playlist.items.clear();
    }
    info.description = info.description.chars().take(12_000).collect();
    let description_len = info.description.len();
    info.description_links.retain(|link| {
        link.range.start <= description_len && link.range.end <= description_len
    });
    info.comments_sort = (None, None);
    info.live_chat = None;

    let mut comments = page.comments.as_ref().and_then(|state| state.ready()).cloned();
    if comments.is_some() {
        // A cached first page is already displayable; no old request token is
        // needed until the fresh Watch response restores current comment actions.
        info.comments_token = None;
    }
    if let Some(data) = comments.as_mut() {
        data.comments.truncate(WATCH_WARM_COMMENTS);
        data.continuation = None;
        data.sort_top_token = None;
        data.sort_new_token = None;
        data.create_params = None;
        data.account = None;
        for comment in &mut data.comments {
            comment.text = comment.text.chars().take(WATCH_WARM_COMMENT_CHARS).collect();
            comment.replies_token = None;
            comment.actions.like.clear();
            comment.actions.unlike.clear();
            comment.actions.reply = None;
        }
    }

    let keep_ids: HashSet<_> = comments.as_ref()
        .into_iter()
        .flat_map(|data| data.comments.iter().map(|comment| comment.id.as_str()))
        .collect();
    let translated_comments = page.translated_comments.iter()
        .filter_map(|(id, text)| keep_ids.contains(id.as_str()).then(|| {
            (id.clone(), text.chars().take(WATCH_WARM_COMMENT_CHARS).collect())
        }))
        .take(WATCH_WARM_COMMENTS)
        .collect();
    let show_original_comments = page.show_original_comments.iter()
        .filter(|id| keep_ids.contains(id.as_str()))
        .cloned()
        .collect();
    Some((key, WatchWarmSnapshot {
        info,
        comments,
        votes: page.votes.clone(),
        translated_comments,
        show_original_comments,
    }))
}

fn save_watch_warm_snapshot(page: &WatchPage) {
    let Some((key, snapshot)) = compact_watch_warm_snapshot(page) else { return };
    let mut cache = watch_warm_cache().lock();
    let now = Instant::now();
    cache.retain(|entry| entry.key != key && watch_warm_is_fresh(entry.saved_at, now));
    cache.push_front(WatchWarmEntry { key, saved_at: Instant::now(), snapshot });
    cache.truncate(WATCH_WARM_ENTRIES);
}

pub(crate) fn player_stopped(video_id: &str) {
    let Some(identity) = watch_related_cache::identity_key() else { return };
    let prefix = format!("{identity}:{video_id}:");
    let now = Instant::now();
    let mut cache = watch_warm_cache().lock();
    for entry in cache.iter_mut().filter(|entry| entry.key.starts_with(&prefix)) {
        entry.saved_at = now;
    }
}

fn compact_related_item(item: Item) -> Item {
    match item {
        Item::Video(video) => Item::Video(crate::player::controller::playlist_queue_stub(video)),
        other => other,
    }
}

/// A comment or reply being written (the Shorts panel uses it too).
pub(crate) struct CommentDraft {
    pub(crate) parent: Option<String>,
    pub(crate) params: String,
    pub(crate) account: Arc<()>,
    pub(crate) input: Entity<InputState>,
    pub(crate) sending: bool,
    pub(crate) quick_video: Option<String>,
    pub(crate) edit_comment: Option<String>,
}

pub struct WatchPage {
    id: String,
    cache_identity: Option<String>,
    player: Entity<Player>,
    playlist_id: Option<String>,
    info: Load<WatchInfo>,
    votes: Option<Votes>,
    /// the like state when the counts were fetched, already part of them
    counted_rating: i8,
    /// the like or dislike just clicked and a count of clicks, for its animation
    rating_pop: (i8, u64),
    desc_expanded: bool,
    comments: Option<Load<CommentPage>>,
    comments_more_loading: bool,
    comments_generation: u64,
    comment_draft: Option<CommentDraft>,
    sending_reactions: HashSet<String>,
    comment_sort_new: bool,
    /// "Timed" view: comments that mention a timestamp, shown once playback reaches it
    comment_timed: bool,
    /// narrow window: the comments are folded into a card above Up Next until opened (#505)
    comments_open: bool,
    /// the last layout was one column
    narrow: bool,
    /// While the timed view is open: refreshes it as playback moves and loads more
    /// comments to find timestamped ones. Dropped (stopped) when the view closes.
    timed_ticker: Option<Task<()>>,
    /// How many timed comments were last shown (repaint only when it changes)
    timed_shown: usize,
    replies: HashMap<String, Load<(Vec<Comment>, Option<String>)>>,
    translated_comments: HashMap<String, String>,
    show_original_comments: HashSet<String>,
    translation_loading: HashSet<String>,
    /// Least-recently-used order for expanded reply threads.
    reply_order: VecDeque<String>,
    /// Monotonic request IDs prevent stale reply pages reopening collapsed threads.
    reply_request_serial: u64,
    reply_requests: HashMap<String, u64>,
    related_more_loading: bool,
    /// Fresh, identity-scoped Up Next cache shown immediately while watch details load.
    related_preview: Option<watch_related_cache::Snapshot>,
    scroll: ScrollHandle,
    /// Only display metadata stays on WatchPage; the playlist models live in the player queue.
    local_playlist: Option<(i64, String)>,
    /// the queue list; it opens scrolled to the video playing (each video is a
    /// new page, so its scroll position isn't kept)
    queue_scroll: ScrollHandle,
    queue_scrolled_to: Option<usize>,
    queue_scroll_pending: bool,
    chat: Option<LiveChat>,
    fullscreen_chat: bool,
    /// repaints the chapters panel when playback moves into another chapter
    chapters_ticker: Option<Task<()>>,
    chapters_shown: Option<usize>,
    _sub: Subscription,
    _music: Subscription,
}

/// The chapters panel beside the player is open (toggled from the player's
/// chapter title or the description; closed again for each new video).
static CHAPTERS_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn toggle_chapters(cx: &mut App) {
    CHAPTERS_OPEN.fetch_xor(true, std::sync::atomic::Ordering::SeqCst);
    cx.refresh_windows();
}

fn chapters_open() -> bool {
    CHAPTERS_OPEN.load(std::sync::atomic::Ordering::SeqCst)
}

/// Builds a timestamp-aware share action for the currently playing Watch video.
fn format_share_timestamp(seconds: u64, readable: bool) -> String {
    if !readable {
        return seconds.to_string();
    }
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    if hours > 0 {
        format!("{hours}h{minutes:02}m{secs:02}s")
    } else if minutes > 0 {
        format!("{minutes}m{secs:02}s")
    } else {
        format!("{secs}s")
    }
}

fn timestamp_share_item(video_id: String) -> crate::ui::app::MenuItem {
    crate::ui::app::MenuItem::new("clock", translate("Copy link with timestamp"), move |_, cx| {
        let (seconds, readable) = {
            let state = player(cx).read(cx);
            let seconds = state.video.as_ref()
                .filter(|video| video.id.as_str() == video_id.as_str())
                .map(|_| state.time.max(0.0).floor() as u64)
                .unwrap_or(0);
            (seconds, store::settings_snapshot().readable_share_timestamps)
        };
        let timestamp = format_share_timestamp(seconds, readable);
        copy_to_clipboard(format!("https://youtu.be/{video_id}?t={timestamp}"), cx);
    })
}

/// Seeks to a chapter or timestamp and brings the player back into view.
fn jump_to(t: f64, window: &mut Window, cx: &mut App) {
    player(cx).update(cx, |p, cx| {
        p.seek_to(t);
        p.set_paused(false, cx);
        cx.notify();
    });
    scroll_page_key("home", false, window);
}

impl WatchPage {
    /// Live tests: (one column, comments open, comments loaded, related loaded).
    #[cfg(test)]
    pub(crate) fn narrow_state(&self) -> (bool, bool, usize, usize) {
        let comments = match &self.comments { Some(Load::Ready(c)) => c.comments.len(), _ => 0 };
        (self.narrow, self.comments_open, comments, self.info.ready().map(|w| w.related.len()).unwrap_or(0))
    }

    /// Live tests: scrolls the page to its bottom.
    #[cfg(test)]
    pub(crate) fn scroll_to_bottom(&self) {
        let max = self.scroll.max_offset();
        self.scroll.set_offset(point(px(0.), -max.y));
    }

    /// Live tests: the chat list's viewport and how far it can scroll, once it has messages.
    #[cfg(test)]
    pub(crate) fn chat_layout(&self) -> Option<(Bounds<Pixels>, Point<Pixels>, usize, Pixels)> {
        let chat = self.chat.as_ref()?;
        (!chat.messages.is_empty()).then(|| (chat.scroll.bounds(), chat.scroll.max_offset(), chat.messages.len(), chat.scroll.offset().y))
    }

    pub fn new(id: String, playlist_id: Option<String>, start: Option<f64>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pl = player(cx);
        let sub = cx.subscribe(&pl, |this: &mut Self, _, ev: &PlayerEvent, cx| {
            match ev {
                PlayerEvent::Ended => this.on_ended(cx),
                PlayerEvent::QueueChanged => cx.notify(),
                PlayerEvent::Feedback => {
                    if crate::ui::music::on(cx) && !crate::ui::music::state(cx).video {
                        cx.notify();
                    }
                }
                // Re-rendering the page lays out every comment, queue row and related
                // video again, so only do it when the glow is actually shown (#307, #332)
                PlayerEvent::Ambient => {
                    let s = store::settings_snapshot();
                    if s.ambient_mode && !s.theater_mode && !cx.global::<UiState>().fullscreen && !crate::ui::music::on(cx) {
                        cx.notify();
                    }
                }
                _ => {}
            }
        });
        // local playlist "local:<id>". Keep the model list temporary: after
        // queue creation the Player owns it, while WatchPage retains only its label.
        let mut local_playlist = None;
        let mut local_playlist_items: Option<(i64, Vec<VideoItem>)> = None;
        if let Some(lp) = playlist_id.as_deref().and_then(|p| p.strip_prefix("local:")).and_then(|n| n.parse::<i64>().ok()) {
            let name = store::playlists().into_iter().find(|p| p.id == lp).map(|p| p.name).unwrap_or_default();
            let items = if crate::incognito::active() {
                store::playlist_items(lp)
            } else {
                store::playlist_item_metadata(lp).into_iter().map(|metadata| VideoItem {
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
                    ..Default::default()
                }).collect()
            };
            local_playlist = Some((lp, name));
            local_playlist_items = Some((lp, items));
        }
        let playing = pl.read(cx).video.as_ref().map(|v| v.id.clone());
        if playing.as_deref() != Some(id.as_str()) {
            let stub = VideoItem { id: id.clone(), thumbnail: innertube::default_thumb(&id), ..Default::default() };
            pl.update(cx, |p, cx| {
                // A metadata-backed playlist queue must resolve its selected model
                // before starting the Watch page; playing the route stub here would
                // bypass the backing cache and lose the selected video's full fields.
                if let Some(pos) = p.queue.iter().position(|v| v.id == id) {
                    p.play_queue_index_with_start(pos, start, cx);
                } else if let Some((playlist_id, items)) = local_playlist_items.take() {
                    if let Some(start_idx) = items.iter().position(|video| video.id == id) {
                        let backing = (!crate::incognito::active()).then_some(
                            crate::player::controller::PlaylistQueueBacking::Local(playlist_id)
                        );
                        p.set_playlist_queue(
                            items,
                            start_idx,
                            None,
                            false,
                            false,
                            backing,
                            cx,
                        );
                        if p.has_playlist_queue_backing() {
                            p.play_queue_index_with_start(start_idx, start, cx);
                        } else if let Some(video) = p.queue.get(start_idx).cloned() {
                            p.play(video, start, cx);
                        } else {
                            p.play(stub, start, cx);
                        }
                    } else {
                        // A direct Watch URL may point to a video that is no longer
                        // in this saved playlist (or the playlist may be empty).
                        // Never substitute the playlist's first item for that URL.
                        p.reset_queue();
                        p.play(stub, start, cx);
                    }
                } else {
                    p.reset_queue();
                    p.play(stub, start, cx);
                }
            });
        } else if let Some(t) = start {
            pl.update(cx, |p, _| p.seek_to(t));
        }
        let (queue_scroll, queue_scrolled_to) = {
            let scroll = ScrollHandle::new();
            let restored = pl.update(cx, |p, _| p.take_queue_scroll().map(|y| (y, p.queue_pos)));
            if let Some((y, pos)) = restored {
                scroll.set_offset(point(px(0.), y));
                (scroll, pos)
            } else {
                (scroll, None)
            }
        };
        let cache_identity = watch_related_cache::identity_key();
        let related_preview = watch_related_cache::load(&id, playlist_id.as_deref());
        let warm_preview = load_watch_warm_snapshot(cache_identity.as_deref(), &id, playlist_id.as_deref());
        let warm_info = warm_preview.as_ref().map(|snapshot| {
            let mut info = snapshot.info.clone();
            if let Some(related) = related_preview.as_ref() {
                info.related = related.items.clone();
                info.related_continuation = related.continuation.clone();
            }
            Load::Ready(info)
        }).unwrap_or(Load::Loading);
        let warm_comments = warm_preview.as_ref()
            .and_then(|snapshot| snapshot.comments.clone())
            .map(Load::Ready);
        let mut s = Self {
            id,
            cache_identity,
            player: pl,
            playlist_id,
            info: warm_info,
            votes: warm_preview.as_ref().and_then(|snapshot| snapshot.votes.clone())
                .filter(|_| store::settings_snapshot().ryd),
            counted_rating: 0,
            rating_pop: (0, 0),
            desc_expanded: false,
            comments: warm_comments,
            comments_more_loading: false,
            comments_generation: 0,
            comment_draft: None,
            sending_reactions: HashSet::new(),
            translated_comments: warm_preview.as_ref().map(|snapshot| snapshot.translated_comments.clone()).unwrap_or_default(),
            show_original_comments: warm_preview.as_ref().map(|snapshot| snapshot.show_original_comments.clone()).unwrap_or_default(),
            translation_loading: HashSet::new(),
            comment_sort_new: false,
            comment_timed: false,
            comments_open: false,
            narrow: false,
            timed_ticker: None,
            timed_shown: 0,
            replies: HashMap::new(),
            reply_order: VecDeque::new(),
            reply_request_serial: 0,
            reply_requests: HashMap::new(),
            related_more_loading: false,
            related_preview,
            scroll: ScrollHandle::new(),
            local_playlist,
            queue_scroll,
            queue_scrolled_to,
            queue_scroll_pending: false,
            chat: None,
            fullscreen_chat: false,
            chapters_ticker: None,
            chapters_shown: None,
            _sub: sub,
            _music: cx.observe_global::<crate::ui::music::MusicMode>(|_, cx| cx.notify()),
        };
        CHAPTERS_OPEN.store(false, std::sync::atomic::Ordering::SeqCst);
        crate::ui::music::note_playlist(s.playlist_id.as_deref(), cx);
        if s.playlist_id.as_deref().is_some_and(|l| l.starts_with("RD")) {
            // a mix (from the Music page or a link): listening rather than watching
            crate::ui::music::offer(cx);
        }
        s.make_chat(window, cx);
        s.load(cx);
        s
    }

    fn make_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = if crate::incognito::active() {
            "Turn off Incognito to chat"
        } else if crate::api::auth::signed_in() || crate::api::web::connected() {
            "Chat…"
        } else {
            "Sign in to chat"
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(translate(placeholder)));
        let sub = cx.subscribe_in(&input, window, |this: &mut Self, st, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                let text = st.read(cx).value().to_string();
                this.send_chat(text, window, cx);
            }
        });
        self.chat = Some(LiveChat {
            messages: Vec::new(),
            error: None,
            top: true,
            hidden: false,
            generation: 0,
            sending: false,
            input,
            scroll: ScrollHandle::new(),
            _input_sub: sub,
        });
    }

    /// Starts (or restarts, after a view switch) polling the live chat.
    fn start_chat(&mut self, cx: &mut Context<Self>) {
        let Some((top_tok, all_tok)) = self.info.ready().and_then(|w| w.live_chat.clone()) else { return };
        let Some(chat) = &mut self.chat else { return };
        chat.generation += 1;
        chat.messages.clear();
        chat.error = None;
        let generation = chat.generation;
        let mut token = if chat.top { top_tok } else { all_tok };
        cx.spawn(async move |this, cx| {
            loop {
                let t = token.clone();
                let res = blocking(move || innertube::live_chat(&t)).await;
                let mut wait = 5000;
                let keep_going = this
                    .update(cx, |this, cx| {
                        let Some(chat) = &mut this.chat else { return false };
                        if chat.generation != generation {
                            return false;
                        }
                        let at_bottom = {
                            let off: f32 = (-chat.scroll.offset().y).into();
                            let max: f32 = chat.scroll.max_offset().y.into();
                            max <= 0.0 || off >= max - 40.0
                        };
                        let go = match res {
                            Ok(b) => {
                                chat.error = None;
                                let seen: std::collections::HashSet<String> = chat.messages.iter().rev().take(300).map(|m| m.id.clone()).collect();
                                chat.messages.extend(b.messages.into_iter().filter(|m| m.id.is_empty() || !seen.contains(&m.id)));
                                if chat.messages.len() > CHAT_KEEP {
                                    let cut = chat.messages.len() - CHAT_KEEP;
                                    chat.messages.drain(..cut);
                                }
                                wait = b.timeout_ms.clamp(1000, 10000);
                                match b.next {
                                    Some(n) => {
                                        token = n;
                                        true
                                    }
                                    None => {
                                        chat.error = Some("Chat has ended".into());
                                        false
                                    }
                                }
                            }
                            Err(e) => {
                                let _ = e;
                                chat.error = Some("Could not load chat, retrying…".into());
                                wait = 10000;
                                true
                            }
                        };
                        if at_bottom {
                            chat.scroll.scroll_to_bottom();
                        }
                        cx.notify();
                        go
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
                cx.background_executor().timer(std::time::Duration::from_millis(wait)).await;
            }
        })
        .detach();
    }

    fn send_chat(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        if !crate::api::auth::signed_in() && !crate::api::web::connected() {
            toast(cx, translate("Sign in to chat"));
            return;
        }
        let Some(w) = self.info.ready() else { return };
        let (channel, video) = (w.channel.id.clone(), w.id.clone());
        let Some(chat) = &mut self.chat else { return };
        if chat.sending {
            return;
        }
        chat.sending = true;
        chat.input.update(cx, |st, cx| st.set_value("", window, cx));
        cx.spawn(async move |this, cx| {
            let t = text.clone();
            let res = blocking(move || crate::api::auth::send_live_chat(&channel, &video, &t)).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(chat) = &mut this.chat {
                    chat.sending = false;
                }
                if let Err(e) = res {
                    toast(cx, tf!("Message not sent: {0}", e));
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_chat(&mut self, height: Option<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let live = self.info.ready().map(|w| w.live_chat.is_some()).unwrap_or(false);
        let p = pal(cx);
        let chat = self.chat.as_ref()?;
        if !live {
            return None;
        }
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(p.border)
            .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(translate("Live chat")))
            .child(chip("chat-top", translate("Top"), chat.top, cx).on_click(cx.listener(|this, _, _, cx| {
                if let Some(c) = &mut this.chat {
                    if !c.top {
                        c.top = true;
                        this.start_chat(cx);
                    }
                }
            })))
            .child(chip("chat-all", translate("All"), !chat.top, cx).on_click(cx.listener(|this, _, _, cx| {
                if let Some(c) = &mut this.chat {
                    if c.top {
                        c.top = false;
                        this.start_chat(cx);
                    }
                }
            })))
            .child(
                icon_button("chat-hide", if chat.hidden { "chevron-down" } else { "chevron-up" }, cx)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(c) = &mut this.chat {
                            c.hidden ^= true;
                        }
                        cx.notify();
                    })),
            );
        let mut panel = div()
            .flex()
            .flex_col()
            .mb_4()
            .rounded_xl()
            .border_1()
            .border_color(p.border)
            .overflow_hidden()
            .when(!chat.hidden, |d| d.when_some(height, |d, h| d.flex_none().h(h)))
            .child(header);
        if chat.hidden {
            return Some(panel.into_any_element());
        }
        let mut list = div()
            .id("chat-list")
            .when(height.is_some(), |d| d.flex_1().min_h_0())
            .when(height.is_none(), |d| d.h(px(440.)))
            .overflow_y_scroll()
            .track_scroll(&chat.scroll)
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2();
        if chat.messages.is_empty() {
            let status = chat.error.as_deref().unwrap_or("Loading chat…");
            list = list.child(div().py_6().flex().justify_center().text_sm().text_color(p.text2).child(translate(status).to_string()));
        }
        for (i, m) in chat.messages.iter().enumerate() {
            let name_color = match m.role {
                ChatRole::Owner => rgb(0xffd600).into(),
                ChatRole::Moderator => rgb(0x5e84f1).into(),
                ChatRole::Member => rgb(0x2ba640).into(),
                ChatRole::Viewer => p.text2,
            };
            let msg_key = if m.id.is_empty() { i.to_string() } else { m.id.clone() };
            let mut row = div()
                .flex()
                .items_start()
                .gap_2()
                .py_1()
                .child(avatar(m.author_photo.as_deref(), px(24.), &m.author, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .items_center()
                                .child(selectable_text(SharedString::from(format!("chat-a-{msg_key}")), m.author.clone()).text_color(name_color).font_weight(FontWeight::MEDIUM))
                                .when(m.role == ChatRole::Moderator, |d| d.child(icon("wrench").size_3().text_color(name_color)))
                                .when(m.verified, |d| d.child(icon("circle-check").size_3().text_color(p.text2)))
                                .when_some(m.paid.clone(), |d, a| d.child(div().px_1p5().rounded_md().bg(rgb(0xe62117)).text_color(white()).text_xs().font_weight(FontWeight::BOLD).child(a))),
                        )
                        .child(selectable_text(SharedString::from(format!("chat-m-{msg_key}")), m.text.clone()).text_color(p.text)),
                );
            if m.paid.is_some() {
                row = row.px_2().rounded_lg().bg(p.hover);
            }
            list = list.child(row);
        }
        if let (Some(e), false) = (&chat.error, chat.messages.is_empty()) {
            list = list.child(div().py_2().text_xs().text_color(p.text3).child(translate(e).to_string()));
        }
        let signed_in = crate::api::auth::signed_in() || crate::api::web::connected();
        let chat_placeholder = if crate::incognito::active() {
            "Turn off Incognito to chat"
        } else if signed_in {
            "Chat…"
        } else {
            "Sign in to chat"
        };
        localize_placeholder(&chat.input, chat_placeholder, window, cx);
        let input_row = div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(p.border)
            .child(div().flex_1().min_w_0().child(Input::new(&chat.input).disabled(!signed_in || chat.sending)))
            .when(signed_in, |d| {
                d.child(icon_button("chat-send", "send", cx).on_click(cx.listener(|this, _, window, cx| {
                    if let Some(c) = &this.chat {
                        let t = c.input.read(cx).value().to_string();
                        this.send_chat(t, window, cx);
                    }
                })))
            });
        // Beside the player the panel is as tall as it, so the wrapper must take the room
        // left between the header and the input (flex, shrinkable): as a plain block it
        // grew to every message, the list never scrolled and pushed the input away (#529).
        let wrap = nested_scroll("chat-wrap", list).when(height.is_some(), |d| d.flex().flex_col().flex_1().min_h_0());
        panel = panel.child(wrap).child(input_row);
        Some(panel.into_any_element())
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let id = self.id.clone();
        let pid = self.playlist_id.clone().filter(|p| !p.starts_with("local:"));
        self.counted_rating = store::rating(&self.id);
        if store::settings_snapshot().ryd {
            let rating_id = id.clone();
            cx.spawn(async move |this, cx| {
                let votes = blocking(move || services::ryd_votes(&rating_id).ok()).await;
                let _ = this.update(cx, |this, cx| {
                    if store::settings_snapshot().ryd {
                        this.votes = votes;
                        save_watch_warm_snapshot(this);
                        cx.notify();
                    }
                });
            }).detach();
        }
        let cached_related = self.related_preview.clone();
        cx.spawn(async move |this, cx| {
            let info = blocking(move || -> anyhow::Result<WatchInfo> {
                let mut w = innertube::watch_page(&id, pid.as_deref())?;
                if let Some(cached) = cached_related {
                    // A fresh identity-matched cache keeps the Up Next list stable when
                    // returning to this video; the watch response still refreshes the
                    // title, description, chapters, comments token and playlist data.
                    w.related = cached.items;
                    w.related_continuation = cached.continuation;
                } else {
                    w.related = std::mem::take(&mut w.related)
                        .into_iter()
                        .take(RELATED_KEEP)
                        .map(compact_related_item)
                        .collect();
                    if w.related.len() >= RELATED_KEEP {
                        w.related_continuation = None;
                    }
                    watch_related_cache::save(
                        &w.id,
                        pid.as_deref(),
                        &w.related,
                        w.related_continuation.as_deref(),
                    );
                }
                Ok(w)
            }).await;
            let _ = this.update(cx, |this, cx| {
                match info {
                    Ok(mut w) => {
                        let s = store::settings_snapshot();
                        let pl = this.player.clone();
                        let chapters = w.chapters.clone();
                        let heatmap = w.heatmap.clone();
                        let full = VideoItem {
                            id: w.id.clone(),
                            title: w.title.clone(),
                            channel_name: w.channel.name.clone(),
                            channel_id: Some(w.channel.id.clone()).filter(|c| !c.is_empty()),
                            channel_avatar: w.channel.avatar.clone(),
                            thumbnail: innertube::default_thumb(&w.id),
                            views_text: Some(w.views_text.clone()),
                            published_text: Some(w.date_text.clone()),
                            is_live: w.is_live,
                            ..Default::default()
                        };
                        pl.update(cx, |p, cx| {
                            if p.video.as_ref().map(|v| v.id == full.id).unwrap_or(false) {
                                p.chapters = chapters;
                                p.heatmap = heatmap;
                                let dur = p.video.as_ref().and_then(|v| v.duration_secs);
                                let mut v = full.clone();
                                v.duration_secs = dur.or(Some(p.duration as u64));
                                v.duration_text = v.duration_secs.filter(|d| *d > 0).map(crate::api::json::format_duration);
                                if p.channel_id.is_none() {
                                    p.channel_id = v.channel_id.clone();
                                }
                                p.video = Some(v.clone());
                                store::history_add(&v);
                                // playlist queue
                                if !p.has_playlist_queue_backing()
                                    && let Some(wp) = &w.playlist
                                    && !wp.items.is_empty()
                                    && merge_playlist_window(&mut p.queue, &mut p.queue_pos, &wp.items, &full.id)
                                {
                                    p.on_queue_replaced();
                                }
                                cx.notify();
                            }
                        });
                        let next = autoplay_candidate(&w.related, &s);
                        if let Some(n) = next.as_ref().filter(|_| s.autoplay_next && pl == player(cx)) {
                            // warm up the autoplay candidate so the next video starts instantly
                            let id = n.id.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(std::time::Duration::from_secs(8));
                                crate::api::streams::prefetch(&id);
                            });
                        }
                        pl.update(cx, |p, cx| {
                            if p.video.as_ref().is_some_and(|video| video.id == w.id) {
                                p.autoplay_next = next;
                                cx.notify();
                            }
                        });
                        let comments_token = w.comments_token.clone();
                        let has_chat = w.live_chat.is_some();
                        if let (Some(pid), Some(list)) = (this.playlist_id.clone(), w.playlist.as_ref()) {
                            crate::ui::music::note_playlist_title(&pid, &list.title, cx);
                        }
                        crate::ui::app::remember_title(&w.id, &w.title);
                        // A backed playlist queue already owns the compact list. The
                        // Watch response also includes a nearby playlist window; after
                        // any legacy merge has run, don't retain another full-model copy
                        // of that window inside WatchInfo.
                        if pl.read(cx).has_playlist_queue_backing() {
                            if let Some(playlist) = w.playlist.as_mut() {
                                playlist.items = std::mem::take(&mut playlist.items)
                                    .into_iter()
                                    .map(crate::player::controller::playlist_queue_stub)
                                    .collect();
                            }
                        }
                        this.related_preview = None;
                        this.info = Load::Ready(w);
                        save_watch_warm_snapshot(this);
                        if has_chat {
                            this.start_chat(cx);
                        }
                        if !s.hide_comments {
                            if let Some(t) = comments_token {
                                this.load_comments(t, false, cx);
                            } else {
                                this.comments = None;
                            }
                        }
                    }
                    Err(e) => this.info = Load::Error(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn on_ended(&mut self, cx: &mut Context<Self>) {
        let playing = self.player.read(cx);
        if self.player != player(cx) || playing.video.as_ref().is_none_or(|video| video.id != self.id) {
            return;
        }
        // another page is open and the video plays in the mini player: the app plays
        // the next one there (`AppView::autoplay_in_mini_player`) instead of this page
        // taking the user away from where they are
        if !crate::ui::app::showing_watch_page(&self.id, cx) {
            return;
        }
        let s = store::settings_snapshot();
        let next = playing.autoplay_next.clone().filter(|_| s.autoplay_next);
        let looping = playing.loop_video;
        if next.is_none() && !looping && s.exit_fullscreen_at_end && cx.global::<UiState>().fullscreen {
            if let Some(w) = crate::ui::pip::main_window(cx) {
                let _ = w.update(cx, |_, window, cx| crate::ui::app::exit_fullscreen(window, cx));
            }
        }
        if !s.autoplay_next {
            return;
        }
        if let Some(v) = next {
            toast(cx, tf!("Up next: {0}", v.title));
            let id = v.id.clone();
            let playback = self.player.clone();
            let finished = self.id.clone();
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(1500)).await;
                let _ = cx.update(|cx| {
                    let p = playback.read(cx);
                    let still_ended = player(cx) == playback && p.eof && p.video.as_ref().is_some_and(|video| video.id == finished);
                    if still_ended {
                        // not `active_window`: that is None while the app is minimized, in the
                        // tray or behind another window, and autoplay must still go on (#316)
                        if let Some(w) = crate::ui::pip::main_window(cx) {
                            let _ = w.update(cx, |_, window, cx| navigate(Route::Watch { id, playlist: None, start: None }, window, cx));
                        }
                    }
                });
            })
            .detach();
        }
    }

    /// Comments already loaded that mention a timestamp, earliest first.
    fn stamped(&self) -> Vec<(f64, Comment)> {
        let Some(Load::Ready(data)) = &self.comments else { return Vec::new() };
        let mut v: Vec<(f64, Comment)> = data.comments.iter().filter_map(|c| first_timestamp(&c.text).map(|t| (t, c.clone()))).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    }

    fn set_timed(&mut self, on: bool, cx: &mut Context<Self>) {
        self.comment_timed = on;
        self.timed_shown = 0;
        self.timed_ticker = on.then(|| {
            cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
                let alive = this.update(cx, |this, cx| {
                    if !this.comment_timed {
                        return false;
                    }
                    let now = this.player.read(cx).time;
                    let shown = this.stamped().iter().filter(|(t, _)| *t <= now + 0.5).count();
                    if shown != this.timed_shown {
                        this.timed_shown = shown;
                        cx.notify();
                    }
                    // keep loading pages (up to a few hundred comments) to find more timestamps
                    if let Some(Load::Ready(c)) = &this.comments {
                        if let (Some(tok), false, true) = (c.continuation.clone(), this.comments_more_loading, c.comments.len() < WATCH_COMMENTS_KEEP) {
                            this.comments_more_loading = true;
                            this.load_comments(tok, true, cx);
                        }
                    }
                    true
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            })
        });
        cx.notify();
    }

    fn load_comments(&mut self, token: String, append: bool, cx: &mut Context<Self>) {
        if !append {
            self.comments_generation += 1;
            if !matches!(&self.comments, Some(Load::Ready(_))) {
                self.comments = Some(Load::Loading);
            }
            // Replies belong to the previous top-level comment ordering.
            self.replies.clear();
            self.reply_order.clear();
            self.reply_requests.clear();
        }
        let generation = self.comments_generation;
        cx.spawn(async move |this, cx| {
            let res = blocking(move || innertube::account_comments(&token)).await;
            let _ = this.update(cx, |this, cx| {
                if this.comments_generation != generation { return; }
                this.comments_more_loading = false;
                match (res, append) {
                    (Ok(page), true) => {
                        if let Some(Load::Ready(c)) = this.comments.as_mut() {
                            let remaining = WATCH_COMMENTS_KEEP.saturating_sub(c.comments.len());
                            c.comments.extend(page.comments.into_iter().take(remaining));
                            c.continuation = if c.comments.len() < WATCH_COMMENTS_KEEP { page.continuation } else { None };
                        }
                    }
                    (Ok(mut page), false) => {
                        if page.sort_top_token.is_none() && page.sort_new_token.is_none() {
                            if let Some(w) = this.info.ready() {
                                (page.sort_top_token, page.sort_new_token) = w.comments_sort.clone();
                            }
                        }
                        page.comments.truncate(WATCH_COMMENTS_KEEP);
                        if page.comments.len() >= WATCH_COMMENTS_KEEP {
                            page.continuation = None;
                        }
                        this.comments = Some(Load::Ready(page))
                    }
                    (Err(e), false) => {
                        if !matches!(&this.comments, Some(Load::Ready(_))) {
                            this.comments = Some(Load::Error(e.to_string()));
                        }
                    },
                    (Err(_), true) => {
                        if let Some(Load::Ready(c)) = this.comments.as_mut() {
                            c.continuation = None;
                        }
                    }
                }
                save_watch_warm_snapshot(this);
                cx.notify();
            });
        })
        .detach();
    }

    fn touch_reply_thread(&mut self, comment_id: &str) {
        self.reply_order.retain(|id| id != comment_id);
        self.reply_order.push_back(comment_id.to_owned());
        while self.reply_order.len() > REPLY_THREAD_LIMIT {
            if let Some(evicted) = self.reply_order.pop_front() {
                self.replies.remove(&evicted);
                self.reply_requests.remove(&evicted);
            }
        }
    }

    fn load_replies(&mut self, comment_id: String, token: String, cx: &mut Context<Self>) {
        let append = matches!(self.replies.get(&comment_id), Some(Load::Ready(_)));
        self.touch_reply_thread(&comment_id);
        if !append {
            self.replies.insert(comment_id.clone(), Load::Loading);
        }
        self.reply_request_serial = self.reply_request_serial.wrapping_add(1).max(1);
        let request_id = self.reply_request_serial;
        self.reply_requests.insert(comment_id.clone(), request_id);
        cx.spawn(async move |this, cx| {
            let res = blocking(move || innertube::account_comments(&token)).await;
            let _ = this.update(cx, |this, cx| {
                // A newer request, collapse, or LRU eviction invalidates this response.
                if this.reply_requests.get(&comment_id) != Some(&request_id)
                    || !this.replies.contains_key(&comment_id)
                {
                    return;
                }
                this.reply_requests.remove(&comment_id);
                match res {
                    Ok(p) => {
                        if let Some(Load::Ready((list, cont))) = this.replies.get_mut(&comment_id) {
                            let remaining = REPLIES_PER_THREAD_LIMIT.saturating_sub(list.len());
                            list.extend(p.comments.into_iter().take(remaining));
                            *cont = if list.len() < REPLIES_PER_THREAD_LIMIT { p.continuation } else { None };
                        } else {
                            let mut comments: Vec<Comment> = p.comments.into_iter().take(REPLIES_PER_THREAD_LIMIT).collect();
                            let continuation = if comments.len() < REPLIES_PER_THREAD_LIMIT { p.continuation } else { None };
                            comments.shrink_to_fit();
                            this.replies.insert(comment_id, Load::Ready((comments, continuation)));
                        }
                    }
                    Err(e) => {
                        this.replies.insert(comment_id, Load::Error(e.to_string()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn load_more_related(&mut self, cx: &mut Context<Self>) {
        let Some(tok) = self.info.ready().and_then(|w| w.related_continuation.clone()) else {
            self.related_more_loading = false;
            return;
        };
        let video_id = self.id.clone();
        let playlist_id = self.playlist_id.clone();
        cx.spawn(async move |this, cx| {
            let res = blocking(move || innertube::related_continue(&tok)).await;
            let snapshot = this.update(cx, |this, cx| {
                this.related_more_loading = false;
                if let (Ok(p), Some(w)) = (res, this.info.ready_mut()) {
                    let remaining = RELATED_KEEP.saturating_sub(w.related.len());
                    w.related.extend(p.items.into_iter().take(remaining).map(compact_related_item));
                    w.related_continuation = if w.related.len() < RELATED_KEEP { p.continuation } else { None };
                } else if let Some(w) = this.info.ready_mut() {
                    // Do not retry an expired continuation on every return to this video.
                    w.related_continuation = None;
                }
                let snapshot = this.info.ready().map(|w| (w.related.clone(), w.related_continuation.clone()));
                cx.notify();
                snapshot
            }).ok().flatten();
            if let Some((items, continuation)) = snapshot {
                blocking(move || {
                    watch_related_cache::save(
                        &video_id,
                        playlist_id.as_deref(),
                        &items,
                        continuation.as_deref(),
                    );
                }).await;
            }
        })
        .detach();
    }

    // ───── sections ─────

    fn render_info(&mut self, w: &WatchInfo, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let s = store::settings_snapshot();
        let subscribed = store::is_subscribed(&w.channel.id);
        let rating = store::rating(&w.id);
        // the fetched counts already hold the vote made before they were fetched;
        // move them by whatever changed since, shown exactly so a vote is visible
        let shift = |n: u64, was: bool, now: bool| (n + now as u64).saturating_sub(was as u64);
        let was = self.counted_rating;
        let base_likes = self.votes.as_ref().map(|v| v.likes).or_else(|| w.likes_text.as_deref().and_then(crate::api::json::parse_count));
        let like_n = base_likes.map(|n| shift(n, was == 1, rating == 1));
        let dislike_n = self.votes.as_ref().map(|v| shift(v.dislikes, was == -1, rating == -1));
        let likes = like_n
            .map(vote_count)
            .or_else(|| w.likes_text.clone().filter(|t| !t.chars().any(|c| c.is_ascii_digit())))
            .unwrap_or_else(|| translate("Like").into());
        let dislikes = dislike_n.map(vote_count);
        let ratio = like_n.zip(dislike_n).filter(|(l, d)| l + d > 0).map(|(l, d)| l as f32 / (l + d) as f32);
        let video_item = player(cx).read(cx).video.clone().unwrap_or_else(|| VideoItem { id: w.id.clone(), title: w.title.clone(), ..Default::default() });
        let cid = w.channel.id.clone();
        let ch_route = Route::Channel(cid.clone());
        let title = if s.dearrow_titles {
            services::branding_cached(&w.id).flatten().and_then(|b| b.title).unwrap_or(w.title.clone())
        } else {
            w.title.clone()
        };
        let v_dl = video_item.clone();
        let v_save = video_item.clone();
        let v_more = video_item.clone();
        let share_id = w.id.clone();
        let channel = w.channel.clone();
        let ch_menu = w.channel.clone();
        let quick_page = cx.entity().downgrade();
        let mut quick_items = Vec::new();
        for group in crate::quickcomment::load().groups {
            let group_id = group.id.clone();
            let label = crate::quickcomment::Data::label(&group);
            let has_comments = group.enabled && group.comments.iter().any(|c| c.enabled && !c.text.trim().is_empty());
            let toggle_id = group_id.clone();
            let mut item = crate::ui::app::MenuItem::new("circle", label, move |_, app| {
                let result = crate::quickcomment::update(|data| {
                    let active = data.groups.iter().find(|g| g.id == toggle_id).is_some_and(|g| g.enabled);
                    data.set_enabled(&toggle_id, !active)
                });
                if result.is_err() { toast(app, translate("At least one group must stay active")); }
                app.refresh_windows();
            }).quick_group(group_id.clone()).keep_open(true);
            let send_id = group_id;
            let page = quick_page.clone();
            item = item.trailing_action(if has_comments { "send" } else { "ban" }, move |window, app| {
                if has_comments {
                    let _ = page.update(app, |this, cx| this.quick_comment_action(Some(send_id.clone()), window, cx));
                }
            }).trailing_action_disabled(!has_comments);
            quick_items.push(item);
        }
        quick_items.push(crate::ui::app::MenuItem::new("settings", translate("Comment settings…"), |window, app| {
            crate::quickcomment::request_settings();
            navigate(Route::Settings, window, app);
        }).divider(true));
        let quick_menu_items = quick_items.clone();
        let quick_menu_scroll = self.scroll.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .pt_3()
            .child(selectable_text(SharedString::from(format!("watch-title-{}", w.id)), title).text_xl().font_weight(FontWeight::BOLD).text_color(p.text))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .id("w-chan")
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .cursor_pointer()
                                    .on_aux_click(middle_click_tab(ch_route.clone()))
                                    .on_click(move |_, window, cx| {
                                        if has_text_selection(window, cx) {
                                            return;
                                        }
                                        navigate(Route::Channel(cid.clone()), window, cx)
                                    })
                                    .on_mouse_down(MouseButton::Right, move |ev: &MouseDownEvent, window, cx| {
                                        cx.stop_propagation();
                                        let subscribed = !crate::incognito::active() && store::is_subscribed(&ch_menu.id);
                                        let items = channel_menu_items(&ch_menu, subscribed);
                                        open_menu(ev.position, items, window, cx);
                                    })
                                    .child(avatar(w.channel.avatar.as_deref(), px(40.), &w.channel.name, cx))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_base()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .child(gpui_kit::base::SelectableText::new(SharedString::from(format!("w-chan-name-{}", w.id)), w.channel.name.clone())),
                                            )
                                            .when_some(w.channel.subscribers_text.clone().filter(|_| !store::settings_snapshot().hide_subscriber_counts), |d, t| d.child(div().text_xs().text_color(p.text2).child(t))),
                                    ),
                            )
                            .child(div().ml_3().child(subscribe_button("w-sub".into(), &channel, subscribed, cx))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .h_9()
                                            .rounded_full()
                                            .bg(p.chip)
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(
                                                div()
                                                    .id("w-like")
                                                    .flex()
                                                    .items_center()
                                                    .h_full()
                                                    .gap_2()
                                                    .pl_4()
                                                    .pr_3()
                                                    .rounded_l_full()
                                                    .cursor_pointer()
                                                    .hover(move |st| st.bg(p.hover))
                                                    .active(move |st| st.bg(p.pressed()))
                                                    .child(rating_icon(1, rating, self.rating_pop, p.text, px(20.)))
                                                    .child(likes)
                                                    .on_click({
                                                        let id = w.id.clone();
                                                        cx.listener(move |this, _, _, cx| {
                                                            let to = if rating == 1 { 0 } else { 1 };
                                                            set_rating(&id, to, cx);
                                                            this.rating_pop = (to, this.rating_pop.1 + 1);
                                                            cx.notify();
                                                        })
                                                    }),
                                            )
                                            .child(div().w(px(1.)).h_6().bg(p.border))
                                            .child(
                                                div()
                                                    .id("w-dislike")
                                                    .flex()
                                                    .items_center()
                                                    .h_full()
                                                    .gap_2()
                                                    .pl_3()
                                                    .pr_4()
                                                    .rounded_r_full()
                                                    .cursor_pointer()
                                                    .hover(move |st| st.bg(p.hover))
                                                    .active(move |st| st.bg(p.pressed()))
                                                    .child(rating_icon(-1, rating, self.rating_pop, p.text, px(20.)))
                                                    .when_some(dislikes, |d, t| d.child(t))
                                                    .on_click({
                                                        let id = w.id.clone();
                                                        cx.listener(move |this, _, _, cx| {
                                                            let to = if rating == -1 { 0 } else { -1 };
                                                            set_rating(&id, to, cx);
                                                            this.rating_pop = (to, this.rating_pop.1 + 1);
                                                            cx.notify();
                                                        })
                                                    }),
                                            ),
                                    )
                                    .when_some(ratio, |d, r| {
                                        d.child(div().mx_4().mt_1().h(px(2.)).rounded_full().bg(p.text3).child(div().h_full().w(relative(r)).bg(p.text)))
                                    }),
                            )
                            .child(
                                div().flex().items_center().h_9().rounded_full().bg(p.chip)
                                    .child(div().id("w-quick-comment").flex().items_center().gap_2().h_full().px_3().rounded_l_full().cursor_pointer()
                                        .hover(move |st| st.bg(p.hover))
                                        .child(icon("message-square").size_4().text_color(p.text))
                                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(translate("Comments")))
                                        .on_click(cx.listener(|this, _, window, cx| this.quick_comment_action(None, window, cx))))
                                    .child(div().w(px(1.)).h_6().bg(p.border))
                                    .child(div().id("w-quick-comment-menu").flex().items_center().justify_center().h_full().px_3().rounded_r_full().cursor_pointer()
                                        .hover(move |st| st.bg(p.hover))
                                        .child(icon("chevron-down").size_4().text_color(p.text))
                                        .on_click(move |ev, window, cx| toggle_quick_comments_menu(ev.position(), quick_menu_items.clone(), Some(quick_menu_scroll.clone()), window, cx))),
                            )
                            .child(pill("w-share", Some("share-2"), "Share", cx).on_click(move |ev, window, cx| {
                                let id = share_id.clone();
                                let items = vec![
                                    crate::ui::app::MenuItem::new("link", translate("Copy link"), move |_, cx| {
                                        copy_to_clipboard(format!("https://youtu.be/{id}"), cx);
                                    }),
                                    timestamp_share_item(share_id.clone()),
                                ];
                                open_menu(ev.position(), items, window, cx);
                            }))
                            .child(pill(
                                "w-dl",
                                Some(if crate::downloads::video_state(&v_dl.id, cx) == Some(true) { "check" } else { "download" }),
                                match crate::downloads::video_state(&v_dl.id, cx) {
                                    Some(true) => "Downloaded",
                                    Some(false) => "Downloading…",
                                    None => "Download",
                                },
                                cx,
                            ).on_click(move |ev, window, cx| {
                                open_menu(ev.position(), download_menu_items(&v_dl, ev.position()), window, cx);
                            }))
                            .child(pill("w-save", Some("bookmark"), "Save", cx).on_click(move |_, window, cx| {
                                crate::ui::app::open_save_dialog(v_save.clone(), window, cx)
                            }))
                            .child(
                                pill("w-more", Some("ellipsis"), "", cx).w_9().px_0().justify_center().on_click(move |ev, window, cx| {
                                    let mut items = video_menu_items(&v_more);
                                    items.push(timestamp_share_item(v_more.id.clone()));
                                    open_menu(ev.position(), items, window, cx);
                                }),
                            ),
                    ),
            )
            .when(!s.hide_description, |d| d.child(self.render_description(w, cx)))
            .into_any_element()
    }

    fn render_description(&mut self, w: &WatchInfo, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let expanded = self.desc_expanded;
        let s = store::settings_snapshot();
        let views = if s.hide_view_counts { String::new() } else { w.views_text.clone() };
        let desc = if expanded {
            w.description.clone()
        } else {
            let end = w.description.match_indices('\n').nth(2).map_or(w.description.len(), |(end, _)| end);
            w.description[..end].trim_end_matches('\r').to_string()
        };
        let chapters = w.chapters.clone();
        div()
            .id("desc")
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_xl()
            .bg(p.chip)
            .when(!expanded, |d| d.cursor_pointer().hover(move |s| s.bg(p.hover)))
            .on_click(cx.listener(|this, _, window, cx| {
                if has_text_selection(window, cx) {
                    return;
                }
                if !this.desc_expanded {
                    this.desc_expanded = true;
                    cx.notify();
                }
            }))
            .child(selectable_text(SharedString::from(format!("watch-meta-{}", w.id)), format!("{views}  {}", w.date_text)).text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(div().text_sm().text_color(p.text).child(rich_text_with_links("desc-text", desc, &w.description_links)))
            .when(expanded && !chapters.is_empty() && !s.hide_chapters, |d| {
                let radius = rems(0.375 * thumbnail_corner_scale());
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .pt_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(translate("Chapters")))
                                .child(
                                    div()
                                        .id("chap-all")
                                        .px_3()
                                        .py_1()
                                        .rounded_full()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.link)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(p.hover))
                                        .child(translate("View all"))
                                        .on_click(|_, window, cx| {
                                            cx.stop_propagation();
                                            CHAPTERS_OPEN.store(true, std::sync::atomic::Ordering::SeqCst);
                                            scroll_page_key("home", false, window);
                                            cx.refresh_windows();
                                        }),
                                ),
                        )
                        .child(div().flex().gap_2().overflow_hidden().children(chapters.into_iter().enumerate().map(|(i, c)| {
                            let t = c.start;
                            div()
                                .id(SharedString::from(format!("chap-{i}")))
                                .flex()
                                .flex_col()
                                .flex_none()
                                .w(px(160.))
                                .gap_1()
                                .p_1()
                                .rounded_lg()
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.hover))
                                .when_some(c.thumbnail.clone(), |d, th| d.child(img(SharedString::from(th)).w(px(152.)).h(px(86.)).rounded(radius)))
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.text).text_ellipsis().line_clamp(2).child(c.title.clone()))
                                .child(div().text_xs().text_color(p.link).child(crate::api::json::format_duration(t as u64)))
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    jump_to(t, window, cx)
                                })
                        }))),
                )
            })
            .child(
                div()
                    .id("desc-toggle")
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .cursor_pointer()
                    .child(translate(if expanded { "Show less" } else { "...more" }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.desc_expanded ^= true;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn comment_account(&self) -> Option<Arc<()>> {
        self.comments.as_ref()?.ready()?.account.as_ref()
            .filter(|account| crate::api::web::is_current_session(account)).cloned()
    }

    fn can_manage_comment(&self, comment: &Comment) -> bool {
        let Some(account) = self.comment_account() else { return false };
        crate::comment_owner::comment_owned_by_account(
            comment,
            crate::api::web::account_channel_id_for_session(&account).as_deref(),
            crate::api::web::account_channel_handle_for_session(&account).as_deref(),
        )
    }

    fn begin_edit_comment(&mut self, comment: &Comment, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_manage_comment(comment) { return; }
        let Some(account) = self.comment_account() else { return };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(translate("Edit comment")));
        input.update(cx, |input, cx| input.set_value(comment.text.clone(), window, cx));
        window.focus(&input.read(cx).focus_handle(cx), cx);
        self.comment_draft = Some(CommentDraft {
            parent: None,
            params: String::new(),
            account,
            input,
            sending: false,
            quick_video: None,
            edit_comment: Some(comment.id.clone()),
        });
        cx.notify();
    }

    fn delete_comment(&mut self, comment: Comment, cx: &mut Context<Self>) {
        if !self.can_manage_comment(&comment) { return; }
        let Some(account) = self.comment_account() else { return };
        let comment_id = comment.id.clone();
        let video_id = self.id.clone();
        cx.spawn(async move |this, cx| {
            let result = blocking(move || innertube::delete_comment(&account, &comment_id, &video_id)).await;
            let _ = this.update(cx, |this, cx| {
                if result.is_ok() {
                    this.replies.clear();
                    if let Some(token) = this.info.ready().and_then(|info| info.comments_token.clone()) {
                        this.load_comments(token, false, cx);
                    }
                    toast(cx, translate("Comment deleted"));
                } else {
                    toast(cx, translate("Couldn't delete the comment"));
                }
                cx.notify();
            });
        }).detach();
    }

    fn compose_comment(&mut self, parent: Option<String>, params: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(account) = self.comment_account() else { return };
        if self.comment_draft.as_ref().is_some_and(|draft| draft.sending) { return; }
        let hint = translate(if parent.is_some() { "Write a reply" } else { "Write a comment" });
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        window.focus(&input.read(cx).focus_handle(cx), cx);
        self.comment_draft = Some(CommentDraft { parent, params, account, input, sending: false, quick_video: None, edit_comment: None });
        cx.notify();
    }

    fn submit_comment(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.comment_draft.as_mut().filter(|draft| !draft.sending) else { return };
        if !crate::api::web::is_current_session(&draft.account) { return; }
        let text = draft.input.read(cx).value().to_string();
        if text.trim().is_empty() { return; }
        let quick_video = draft.quick_video.clone();
        let edit_id = draft.edit_comment.clone();
        let editing = edit_id.is_some();
        let video_id = self.id.clone();
        if let Some(id) = quick_video.as_deref() {
            if crate::quickcomment::load().already_commented(id) {
                toast(cx, translate("A Quick Comment was already posted on this video"));
                return;
            }
            if let Err(wait) = crate::quickcomment::begin() {
                toast(cx, match wait {
                    crate::quickcomment::Wait::Busy => translate("A Quick Comment is already being sent").to_string(),
                    crate::quickcomment::Wait::Cooldown(seconds) => tf!("Please wait {0}s before the next Quick Comment", seconds),
                });
                return;
            }
        }
        let (account, parent, params) = (draft.account.clone(), draft.parent.clone(), draft.params.clone());
        draft.sending = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let reply = parent.is_some();
            let result = blocking(move || {
                if let Some(comment_id) = edit_id {
                    innertube::edit_comment(&account, &comment_id, &video_id, &text)
                } else if reply {
                    innertube::post_reply(&account, &params, &text)
                } else {
                    innertube::post_comment(&account, &params, &text)
                }
            })
            .await;
            if let Some(id) = quick_video.as_deref() {
                if result.is_ok() { crate::quickcomment::update(|data| data.mark_commented(id)); }
                crate::quickcomment::finish(result.is_ok());
            }
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.comment_draft = None;
                        let page = this.comments.as_ref().and_then(Load::ready);
                        let sorted = page.and_then(|page| page.sort_new_token.clone());
                        let initial = this.info.ready().and_then(|info| info.comments_token.clone());
                        if parent.is_none() {
                            this.comment_sort_new = sorted.is_some();
                        }
                        let token = if this.comment_sort_new { sorted.or(initial) } else { initial };
                        this.replies.clear();
                        if let Some(token) = token { this.load_comments(token, false, cx); }
                        toast(cx, translate(if editing { "Comment updated" } else if parent.is_some() { "Reply posted" } else { "Comment posted" }));
                    }
                    Err(_) => {
                        if let Some(draft) = this.comment_draft.as_mut() { draft.sending = false; }
                        toast(cx, translate(if editing { "Couldn't update the comment" } else { "Couldn't post the comment" }));
                    }
                }
                cx.notify();
            });
        }).detach();
    }

    fn quick_comment_action(&mut self, group: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(info) = self.info.ready() else { toast(cx, translate("Video information is still loading")); return; };
        let id = info.id.clone();
        let comments_token = info.comments_token.clone();
        let Some(params) = self.comments.as_ref().and_then(Load::ready).and_then(|page| page.create_params.clone()) else {
            if let Some(token) = comments_token {
                self.load_comments(token, false, cx);
                toast(cx, translate("Loading comments — try again in a moment"));
            } else {
                toast(cx, translate("Comments are unavailable for this video"));
            }
            return;
        };
        let Some(account) = self.comment_account() else { toast(cx, translate("Sign in to post comments")); return; };
        let data = crate::quickcomment::load();
        if data.already_commented(&id) { toast(cx, translate("A Quick Comment was already posted on this video")); return; }
        let text = if let Some(group) = group.as_deref() {
            data.pick_from(group, rand::rng().random_range(0..usize::MAX))
        } else {
            data.pick(rand::rng().random_range(0..usize::MAX))
        };
        let Some(text) = text else { toast(cx, translate("No active comments in this group")); return; };
        if store::rating(&id) != 1 { set_rating(&id, 1, cx); }
        self.compose_comment(None, params, window, cx);
        if let Some(draft) = self.comment_draft.as_mut() {
            draft.quick_video = Some(id);
            draft.input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
        if !data.confirm_first { self.submit_comment(cx); }
        else { toast(cx, translate("Comment ready — review and send it")); }
        let _ = account;
    }

    fn comment_editor(&self, parent: Option<&str>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let draft = self.comment_draft.as_ref().filter(|draft| {
            draft.edit_comment.as_deref().map(|id| parent == Some(id)).unwrap_or(draft.parent.as_deref() == parent)
        })?;
        if !crate::api::web::is_current_session(&draft.account) { return None; }
        Some(div().flex().flex_col().gap_2()
            .child(Input::new(&draft.input).disabled(draft.sending))
            .child(div().flex().justify_end().gap_2()
                .when(draft.edit_comment.is_none(), |d| d.child(pill("comment-quick", Some("message-square"), "Comments", cx).h_9().px_3().text_sm().when(!draft.sending, |button| {
                    button.on_click(cx.listener(|this, _, window, cx| this.quick_comment_action(None, window, cx)))
                })))
                .child(pill("comment-cancel", None, "Cancel", cx).when(!draft.sending, |button| {
                    button.on_click(cx.listener(|this, _, _, cx| { this.comment_draft = None; cx.notify(); }))
                }))
                .child(pill("comment-submit", Some("send"), if draft.sending { "Sending…" } else if draft.edit_comment.is_some() { "Save changes" } else if parent.is_some() { "Reply" } else { "Post comment" }, cx)
                    .when(!draft.sending, |button| button.on_click(cx.listener(|this, _, _, cx| this.submit_comment(cx)))))
            ).into_any_element())
    }

    fn translate_comment(&mut self, id: String, original: String, cx: &mut Context<Self>) {
        if self.translated_comments.contains_key(&id) || !self.translation_loading.insert(id.clone()) {
            return;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = blocking(move || innertube::translate_comment(&original, "uk")).await;
            let _ = this.update(cx, |this, cx| {
                this.translation_loading.remove(&id);
                match result {
                    Ok(text) if !text.trim().is_empty() => {
                        if this.translated_comments.len() >= WATCH_WARM_COMMENTS * 2 {
                            if let Some(oldest) = this.translated_comments.keys().next().cloned() {
                                this.translated_comments.remove(&oldest);
                                this.show_original_comments.remove(&oldest);
                            }
                        }
                        this.translated_comments.insert(id, text);
                    }
                    _ => toast(cx, translate("Could not translate this comment")),
                }
                cx.notify();
            });
        }).detach();
    }

    fn toggle_comment_like(&mut self, comment: Comment, cx: &mut Context<Self>) {
        let Some(account) = self.comment_account() else { return; };
        let id = comment.id;
        let liked = !comment.actions.liked;
        let actions = if liked { comment.actions.like } else { comment.actions.unlike };
        if actions.is_empty() || !self.sending_reactions.insert(id.clone()) { return; }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let connection = account.clone();
            let result = blocking(move || innertube::react_to_comment(&connection, &actions)).await;
            let _ = this.update(cx, |this, cx| {
                this.sending_reactions.remove(&id);
                if result.is_ok() && crate::api::web::is_current_session(&account) {
                    let update = |c: &mut Comment| {
                        c.actions.liked = liked;
                        c.likes = if liked { &c.actions.liked_count } else { &c.actions.unliked_count }.clone();
                    };
                    if let Some(Load::Ready(page)) = this.comments.as_mut() {
                        page.comments.iter_mut().filter(|c| c.id == id).for_each(update);
                    }
                    for replies in this.replies.values_mut() {
                        if let Load::Ready((list, _)) = replies {
                            list.iter_mut().filter(|c| c.id == id).for_each(update);
                        }
                    }
                } else if result.is_err() {
                    toast(cx, translate("Couldn't update the reaction"));
                }
                cx.notify();
            });
        }).detach();
    }

    fn render_comment(&mut self, c: &Comment, is_reply: bool, cx: &mut Context<Self>) -> AnyElement {
        self.render_comment_t(c, is_reply, false, cx)
    }

    /// A reply and, hanging under it, the replies that answer it.
    fn reply_subtree(&mut self, list: &[Comment], parents: &[Option<usize>], i: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let kids: Vec<usize> = (i + 1..list.len()).filter(|&j| parents[j] == Some(i)).collect();
        let me = self.render_comment_t(&list[i], true, !kids.is_empty(), cx);
        if kids.is_empty() {
            return me;
        }
        let mut col = div().flex().flex_col().child(me);
        for (k, &j) in kids.iter().enumerate() {
            col = col.child(thread_branch(self.reply_subtree(list, parents, j, cx), k + 1 == kids.len(), 24., p.border));
        }
        col.into_any_element()
    }

    /// `thread`: draw the thread line down from the avatar (replies hang below).
    fn render_comment_t(&mut self, c: &Comment, is_reply: bool, thread: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let cid = c.id.clone();
        let token = c.replies_token.clone();
        let replies = self.replies.get(&c.id);
        let author_id = c.author_id.clone();
        let translated_text = self.translated_comments.get(&c.id).cloned();
        let showing_original = self.show_original_comments.contains(&c.id);
        let mut displayed_comment = c.clone();
        if let Some(text) = translated_text.as_ref().filter(|_| !showing_original) {
            displayed_comment.text = text.clone();
        }
        let mut el = div()
            .flex()
            .gap_4()
            .child({
                let a = avatar(c.author_avatar.as_deref(), px(if is_reply { 24. } else { 40. }), &c.author, cx).into_any_element();
                if thread || (!is_reply && replies.is_some()) {
                    // the thread line starts under the avatar of an opened comment
                    div().flex().flex_col().items_center().flex_none().child(a).child(div().flex_1().w(px(2.)).mt_1().bg(p.border)).into_any_element()
                } else {
                    a
                }
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .when(c.is_pinned, |d| d.child(div().flex().items_center().gap_1().text_xs().text_color(p.text2).child(icon("pin").size_3().text_color(p.text2)).child(translate("Pinned"))))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id(SharedString::from(format!("ca-{}", c.id)))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .cursor_pointer()
                                    .when(c.is_creator, |d| d.px_2().rounded_full().bg(p.hover))
                                    .text_color(p.text)
                                    .child(gpui_kit::base::SelectableText::new(SharedString::from(format!("ca-txt-{}", c.id)), c.author.clone()))
                                    .on_click(move |_, window, cx| {
                                        if has_text_selection(window, cx) {
                                            return;
                                        }
                                        if let Some(a) = author_id.clone() {
                                            navigate(Route::Channel(a), window, cx)
                                        }
                                    }),
                            )
                            .when(c.is_verified, |d| d.child(icon("badge-check").size_3().text_color(p.text2)))
                            .child(div().text_xs().text_color(p.text2).child(c.published.clone()))
                            .when(self.can_manage_comment(c), |d| {
                                let edit_page = cx.entity().downgrade();
                                let delete_page = edit_page.clone();
                                let edit = c.clone();
                                let delete = c.clone();
                                let items = vec![
                                    crate::ui::app::MenuItem::new("pencil", translate("Edit"), move |window, app| {
                                        let _ = edit_page.update(app, |this, cx| this.begin_edit_comment(&edit, window, cx));
                                    }),
                                    crate::ui::app::MenuItem::new("trash-2", translate("Delete"), move |window, app| {
                                        let page = delete_page.clone();
                                        let delete = delete.clone();
                                        crate::ui::app::confirm("Delete comment?", "This comment will be permanently deleted.", "Delete", window, app, move |_, app| {
                                            let _ = page.update(app, |this, cx| this.delete_comment(delete.clone(), cx));
                                        });
                                    }),
                                ];
                                d.child(div()
                                    .id(SharedString::from(format!("comment-actions-{}", c.id)))
                                    .size(px(28.))
                                    .flex().items_center().justify_center()
                                    .rounded_full().cursor_pointer()
                                    .hover(move |s| s.bg(p.hover))
                                    .child(icon("ellipsis").size_4().text_color(p.text2))
                                    .on_click(move |ev, window, app| crate::ui::app::open_menu(ev.position(), items.clone(), window, app)))
                            }),
                    )
                    .child(div().text_sm().text_color(p.text).child(comment_body(format!("ct-{}", c.id), &displayed_comment, cx)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .text_xs()
                            .text_color(p.text2)
                            .child({
                                let can_react = self.comment_account().is_some()
                                    && !self.sending_reactions.contains(&c.id)
                                    && !(if c.actions.liked { &c.actions.unlike } else { &c.actions.like }).is_empty();
                                let comment = c.clone();
                                div().id(SharedString::from(format!("comment-like-{}", c.id)))
                                    .flex().items_center().gap_1().p_1().rounded_md()
                                    .child(icon("thumbs-up").size_4().text_color(if c.actions.liked { p.link } else { p.text2 }))
                                    .child(c.likes.clone())
                                    .when(can_react, |button| button.cursor_pointer().hover(move |s| s.bg(p.hover))
                                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_comment_like(comment.clone(), cx))))
                            })
                            .child(icon("thumbs-down").size_4().text_color(p.text2))
                            .when_some(c.actions.reply.clone().filter(|_| self.comment_account().is_some()), |d, params| {
                                let id = c.id.clone();
                                d.child(pill(SharedString::from(format!("comment-reply-{}", id)), None, "Reply", cx)
                                    .on_click(cx.listener(move |this, _, window, cx| this.compose_comment(Some(id.clone()), params.clone(), window, cx))))
                            })
                            .when(c.hearted, |d| d.child(icon("heart").size_4().text_color(rgb(0xff0033))))
                            .child({
                                let id = c.id.clone();
                                let original = c.text.clone();
                                let loading = self.translation_loading.contains(&c.id);
                                let has_translation = translated_text.is_some();
                                let label = if loading {
                                    "Translating…"
                                } else if has_translation && !showing_original {
                                    "Show original"
                                } else if has_translation {
                                    "Show translation"
                                } else {
                                    "Translate to Ukrainian"
                                };
                                div()
                                    .id(SharedString::from(format!("comment-translate-{id}")))
                                    .px_1()
                                    .text_xs()
                                    .text_color(p.link)
                                    .child(translate(label))
                                    .when(!loading, |button| button.cursor_pointer().hover(move |s| s.bg(p.hover))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if has_translation {
                                                if showing_original {
                                                    this.show_original_comments.remove(&id);
                                                } else {
                                                    this.show_original_comments.insert(id.clone());
                                                }
                                                cx.notify();
                                            } else {
                                                this.translate_comment(id.clone(), original.clone(), cx);
                                            }
                                        })))
                            }),
                    )
                    .children(self.comment_editor(Some(&c.id), cx))
                    .when_some(token.filter(|_| !is_reply), |d, tok| {
                        let open = replies.is_some();
                        let cid2 = cid.clone();
                        d.child(
                            div()
                                .id(SharedString::from(format!("cr-btn-{}", c.id)))
                                .flex()
                                // as wide as its text (it stretched across the column)
                                .self_start()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py_1p5()
                                .rounded_full()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.link)
                                .cursor_pointer()
                                // youtube.com tints its replies button blue on hover and press
                                .hover(move |s| s.bg(p.link.opacity(0.15)))
                                .active(move |s| s.bg(p.link.opacity(0.25)))
                                .child(icon(if open { "chevron-up" } else { "chevron-down" }).size_4().text_color(p.link))
                                .child(reply_count_label(&c.reply_count))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.replies.contains_key(&cid2) {
                                        this.replies.remove(&cid2);
                                        this.reply_order.retain(|id| id != &cid2);
                                        this.reply_requests.remove(&cid2);
                                        cx.notify();
                                    } else {
                                        this.load_replies(cid2.clone(), tok.clone(), cx);
                                    }
                                })),
                        )
                    }),
            )
            .into_any_element();
        if let Some(r) = replies {
            let r: Option<Result<(Vec<Comment>, Option<String>), String>> = match r {
                Load::Loading => None,
                Load::Error(e) => Some(Err(e.clone())),
                Load::Ready((l, c)) => Some(Ok((l.clone(), c.clone()))),
            };
            let mut col = div().flex().flex_col();
            match r {
                None => col = col.child(thread_branch(spinner(cx).into_any_element(), true, 40., p.border)),
                Some(Err(e)) => col = col.child(thread_branch(div().text_xs().text_color(p.text2).child(e).into_any_element(), true, 40., p.border)),
                Some(Ok((list, cont))) => {
                    // replies to replies nest under the reply they answer
                    let parents = reply_parents(&list);
                    let roots: Vec<usize> = (0..list.len()).filter(|&i| parents[i].is_none()).collect();
                    for (k, &i) in roots.iter().enumerate() {
                        let last = k + 1 == roots.len() && cont.is_none();
                        col = col.child(thread_branch(self.reply_subtree(&list, &parents, i, cx), last, 40., p.border));
                    }
                    if let Some(tok) = cont {
                        let cid3 = cid.clone();
                        col = col.child(thread_branch(
                            div()
                                .id(SharedString::from(format!("cr-more-{cid}")))
                                .text_sm()
                                .text_color(p.link)
                                .cursor_pointer()
                                .child(translate("Show more replies"))
                                .on_click(cx.listener(move |this, _, _, cx| this.load_replies(cid3.clone(), tok.clone(), cx)))
                                .into_any_element(),
                            true,
                            40.,
                            p.border,
                        ));
                    }
                }
            }
            el = div().flex().flex_col().child(el).child(col).into_any_element();
        }
        el
    }

    /// One column (narrow window): the comments as one card, like YouTube's app, so Up
    /// Next follows the video's details instead of coming after every comment (#505).
    fn render_comments_card(&mut self, w: &WatchInfo, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        if store::settings_snapshot().hide_comments || (self.comments.is_none() && w.comments_token.is_none()) {
            return self.render_comments(w, cx);
        }
        let ready = match &self.comments {
            Some(Load::Ready(c)) => Some(c.clone()),
            _ => None,
        };
        let count = ready.as_ref().and_then(|c| c.count_text.clone()).or(w.comment_count_text.clone()).unwrap_or_default();
        let first = ready.as_ref().and_then(|c| c.comments.first().cloned());
        div()
            .id("comments-card")
            .mt_4()
            .p_3()
            .rounded_xl()
            .bg(p.chip)
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(p.text).child(translate("Comments").to_string()))
                    .child(div().text_sm().text_color(p.text2).child(count.replace(" Comments", "").replace(" comments", "")))
                    .child(div().flex_1())
                    .child(icon("chevron-down").size_4().text_color(p.text2)),
            )
            .child(match first {
                Some(c) => div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(avatar(c.author_avatar.as_deref(), px(24.), &c.author, cx))
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(p.text).child(c.text.replace('\n', " "))),
                None => div().text_sm().text_color(p.text2).child(if ready.is_some() { translate("No comments yet") } else { translate("Loading…") }.to_string()),
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.comments_open = true;
                cx.notify();
            }))
            .into_any_element()
    }

    fn render_comments(&mut self, w: &WatchInfo, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        if store::settings_snapshot().hide_comments {
            return div().into_any_element();
        }
        let Some(state) = &self.comments else {
            return div().py_4().text_sm().text_color(p.text2).child(if w.comments_token.is_none() { translate("Comments are turned off.") } else { "" }).into_any_element();
        };
        let data = match state {
            Load::Loading => return spinner(cx).into_any_element(),
            Load::Error(e) => return selectable_text("watch-comments-err", tf!("Could not load comments: {0}", e)).py_4().text_sm().text_color(p.text2).into_any_element(),
            Load::Ready(c) => c.clone(),
        };
        let sort_new = self.comment_sort_new;
        let timed = self.comment_timed;
        let (top, new) = (data.sort_top_token.clone(), data.sort_new_token.clone());
        let mut col = div().flex().flex_col().gap_6().pt_6().child(
            div()
                .flex()
                .items_center()
                .gap_6()
                .child(div().text_xl().font_weight(FontWeight::BOLD).text_color(p.text).child({
                    let n = data.count_text.clone().or(w.comment_count_text.clone()).unwrap_or_default();
                    if n.to_lowercase().contains("comment") { n } else { tf!("{0} Comments", n).trim().to_string() }
                }))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .when_some(top, |d, t| {
                            d.child(chip("c-top", translate("Top"), !sort_new && !timed, cx).on_click(cx.listener(move |this, _, _, cx| {
                                this.comment_sort_new = false;
                                this.set_timed(false, cx);
                                this.load_comments(t.clone(), false, cx);
                            })))
                        })
                        .child(chip("c-timed", translate("Timed"), timed, cx).on_click(cx.listener(|this, _, _, cx| {
                            let on = !this.comment_timed;
                            this.set_timed(on, cx);
                        })))
                        .when_some(new, |d, t| {
                            d.child(chip("c-new", translate("Newest"), sort_new && !timed, cx).on_click(cx.listener(move |this, _, _, cx| {
                                this.comment_sort_new = true;
                                this.set_timed(false, cx);
                                this.load_comments(t.clone(), false, cx);
                            })))
                        }),
                )
                // one column: fold them back into their card, Up Next is below
                .when(self.narrow, |d| {
                    d.child(div().flex_1()).child(icon_button("comments-fold", "chevron-up", cx).on_click(cx.listener(|this, _, _, cx| {
                        this.comments_open = false;
                        cx.notify();
                    })))
                }),
        );
        if let Some(editor) = self.comment_editor(None, cx) {
            col = col.child(editor);
        } else if let Some(params) = data.create_params.clone().filter(|_| self.comment_account().is_some()) {
            col = col.child(pill("comment-compose", Some("message-square"), "Write a comment", cx).on_click(
                cx.listener(move |this, _, window, cx| this.compose_comment(None, params.clone(), window, cx)),
            ));
        } else if self.comment_account().is_none() && crate::api::web::connected() {
            if let Some(token) = w.comments_token.clone() {
                col = col.child(pill("comment-reload", Some("refresh-cw"), "Reload comments", cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.load_comments(token.clone(), false, cx))));
            }
        } else if crate::incognito::active() {
            col = col.child(pill("comment-incognito", Some("incognito"), "Turn off Incognito to post comments", cx)
                .on_click(|_, _, cx| crate::ui::app::set_incognito(false, cx)));
        } else if !crate::api::web::connected() {
            col = col.child(pill("comment-connect", Some("circle-user"), "Connect to post comments", cx)
                .on_click(|_, _, cx| crate::ui::app::open_web_sign_in(cx)));
        }
        if timed {
            // like youtube.com: a comment shows up once the video reaches the moment
            // it's about, the latest one on top
            let now = player(cx).read(cx).time;
            let stamped = self.stamped();
            let total = stamped.len();
            let mut reached: Vec<(f64, Comment)> = stamped.into_iter().filter(|(t, _)| *t <= now + 0.5).collect();
            reached.reverse();
            let later = total - reached.len();
            col = col.child(div().text_sm().text_color(p.text2).child(if total == 0 {
                if data.continuation.is_some() && data.comments.len() < WATCH_COMMENTS_KEEP {
                    tf!("Looking for comments with timestamps… ({0} checked)", data.comments.len())
                } else {
                    tf!("None of the {0} comments checked mention a timestamp.", data.comments.len())
                }
            } else if reached.is_empty() {
                tf!("Comments appear here as the video reaches the moment they mention ({0} so far).", total)
            } else if later > 0 {
                tf!("{0} more later in the video", later)
            } else {
                String::new()
            }));
            for (i, (t, c)) in reached.iter().enumerate() {
                let t2 = *t;
                col = col.child(
                    div()
                        .flex()
                        .gap_3()
                        .p_2()
                        .rounded_lg()
                        .when(i == 0, |d| d.bg(p.hover))
                        .child(
                            div()
                                .id(SharedString::from(format!("ctime-{}", c.id)))
                                .flex_none()
                                .h_6()
                                .px_2()
                                .flex()
                                .items_center()
                                .rounded_md()
                                .bg(p.chip)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.link)
                                .cursor_pointer()
                                .child(crate::api::json::format_duration(*t as u64))
                                .on_click(move |_, _, cx| {
                                    player(cx).update(cx, |p, cx| {
                                        p.seek_to(t2);
                                        p.set_paused(false, cx);
                                        cx.notify();
                                    })
                                }),
                        )
                        .child(div().flex_1().min_w_0().child(self.render_comment(c, false, cx))),
                );
            }
        } else {
            for c in &data.comments {
                col = col.child(self.render_comment(c, false, cx));
            }
        }
        if data.continuation.is_some() && self.comments_more_loading {
            col = col.child(spinner(cx));
        }
        col.into_any_element()
    }

    /// YouTube's "In this video" panel: every chapter, the one playing marked,
    /// each a click away.
    fn render_chapters_panel(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (chapters, now) = {
            let r = player(cx).read(cx);
            (r.chapters.clone(), r.time)
        };
        if !chapters_open() || chapters.len() < 2 || store::settings_snapshot().hide_chapters {
            self.chapters_ticker = None;
            return None;
        }
        let current = chapters.iter().rposition(|c| c.start <= now + 0.01);
        self.chapters_shown = current;
        if self.chapters_ticker.is_none() {
            self.chapters_ticker = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
                let alive = this.update(cx, |this, cx| {
                    let r = player(cx).read(cx);
                    let cur = r.chapters.iter().rposition(|c| c.start <= r.time + 0.01);
                    if cur != this.chapters_shown {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }));
        }
        let p = pal(cx);
        let radius = rems(0.375 * thumbnail_corner_scale());
        let mut list = div().id("chapters-list").flex().flex_col().max_h(px(480.)).overflow_y_scroll().py_1();
        for (i, c) in chapters.iter().enumerate() {
            let t = c.start;
            let active = current == Some(i);
            list = list.child(
                div()
                    .id(SharedString::from(format!("chp-{i}")))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .cursor_pointer()
                    .when(active, |d| d.bg(p.hover))
                    .hover(move |s| s.bg(p.hover))
                    .child(match c.thumbnail.clone() {
                        Some(th) => img(SharedString::from(th)).w(px(112.)).h(px(63.)).flex_none().rounded(radius).into_any_element(),
                        None => div()
                            .w(px(28.))
                            .flex_none()
                            .text_sm()
                            .text_center()
                            .text_color(if active { p.accent } else { p.text2 })
                            .child(if active { "▶".to_string() } else { (i + 1).to_string() })
                            .into_any_element(),
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.text).text_ellipsis().line_clamp(2).child(c.title.clone()))
                            .child(
                                div()
                                    .w_auto()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.link)
                                    .child(crate::api::json::format_duration(t as u64)),
                            ),
                    )
                    .on_click(move |_, window, cx| jump_to(t, window, cx)),
            );
        }
        Some(
            div()
                .flex()
                .flex_col()
                .rounded_xl()
                .border_1()
                .border_color(p.border)
                .overflow_hidden()
                .mb_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .p_3()
                        // the panel's overflow_hidden clips to a rectangle, so the header rounds its own top corners
                        .rounded_t_xl()
                        .bg(p.surface)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_base().font_weight(FontWeight::BOLD).text_color(p.text).child(translate("Chapters")))
                                .child(div().text_xs().text_color(p.text2).child(format!("{} / {}", current.map(|c| c + 1).unwrap_or(0), chapters.len()))),
                        )
                        .child(icon_button("chp-close", "x", cx).on_click(|_, _, cx| {
                            CHAPTERS_OPEN.store(false, std::sync::atomic::Ordering::SeqCst);
                            cx.refresh_windows();
                        })),
                )
                .child(nested_scroll("chapters-wrap", list))
                .into_any_element(),
        )
    }

    fn render_queue_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = pal(cx);
        let pl = player(cx);
        let (queue_len, pos) = {
            let r = pl.read(cx);
            (r.queue.len(), r.queue_pos)
        };
        if queue_len < 2 {
            return None;
        }
        let title = self
            .info
            .ready()
            .and_then(|w| w.playlist.as_ref().map(|p| p.title.clone()))
            .or(self.local_playlist.as_ref().map(|l| l.1.clone()))
            .unwrap_or_else(|| translate("Queue").into());
        let mut list = div().id("queue-list").flex().flex_col().max_h(px(400.)).overflow_y_scroll().track_scroll(&self.queue_scroll);

        // Queue rows are virtualized; clone only the small metadata stubs near the
        // viewport instead of cloning/building the entire player queue on every render.
        let viewport_height: f32 = self.queue_scroll.bounds().size.height.into();
        let laid_out = viewport_height > 0.0;
        let mut scroll_top: f32 = (-self.queue_scroll.offset().y).into();
        match queue_scroll_action(pos, self.queue_scrolled_to, laid_out, self.queue_scroll_pending) {
            QueueScrollAction::ScrollTo(target) => {
                self.queue_scrolled_to = pos;
                let desired = target as f32 * QUEUE_ROW_HEIGHT;
                let max_scroll = (queue_len as f32 * QUEUE_ROW_HEIGHT - viewport_height).max(0.0);
                scroll_top = desired.min(max_scroll);
                self.queue_scroll.set_offset(point(px(0.), px(-scroll_top)));
            }
            QueueScrollAction::DeferUntilLaidOut => {
                self.queue_scroll_pending = true;
                cx.on_next_frame(window, |this, _, cx| {
                    this.queue_scroll_pending = false;
                    cx.notify();
                });
            }
            QueueScrollAction::None => {}
        }

        let range = queue_virtual_range(queue_len, scroll_top, viewport_height);
        let visible_queue: Vec<(usize, VideoItem)> = pl.read(cx).queue.iter()
            .enumerate()
            .skip(range.start)
            .take(range.end.saturating_sub(range.start))
            .map(|(index, video)| (index, video.clone()))
            .collect();

        if range.start > 0 {
            list = list.child(div().h(px(QUEUE_ROW_HEIGHT * range.start as f32)).flex_none());
        }
        for (i, v) in &visible_queue {
            let index = *i;
            let mut extra = Vec::new();
            if index > 0 {
                let plm = pl.clone();
                extra.push(crate::ui::app::MenuItem::new("arrow-up", translate("Move up"), move |_, cx| {
                    plm.update(cx, |p, cx| p.move_queue_item(index, index - 1, cx));
                }));
            }
            if index + 1 < queue_len {
                let plm = pl.clone();
                extra.push(crate::ui::app::MenuItem::new("arrow-down", translate("Move down"), move |_, cx| {
                    plm.update(cx, |p, cx| p.move_queue_item(index, index + 1, cx));
                }));
            }
            // The playing video stays: removing it would leave the queue without a position.
            if pos != Some(index) {
                let plr = pl.clone();
                extra.push(crate::ui::app::MenuItem::new("list-x", translate("Remove from queue"), move |_, cx| {
                    plr.update(cx, |p, cx| {
                        if index < p.queue.len() {
                            p.queue.remove(index);
                            if let Some(cur) = p.queue_pos.filter(|c| *c > index) {
                                p.queue_pos = Some(cur - 1);
                            }
                            cx.notify();
                        }
                    })
                }));
            }
            let plc = pl.clone();
            let page = cx.entity().downgrade();
            list = list.child(
                div()
                    .flex()
                    .flex_none()
                    .h(px(QUEUE_ROW_HEIGHT))
                    .items_center()
                    .gap_1()
                    .px_2()
                    .child(div().w_5().text_xs().text_color(p.text2).text_center().child(if pos == Some(index) { "▶".to_string() } else { (index + 1).to_string() }))
                    .child(compact_row_with(
                        v,
                        pos == Some(index),
                        Some(Arc::new(move |_, cx: &mut App| {
                            let y = page.upgrade().map(|e| e.read(cx).queue_scroll.offset().y);
                            plc.update(cx, |p, cx| {
                                if let Some(y) = y {
                                    p.save_queue_scroll(y);
                                }
                                p.play_queue_index(index, cx);
                            });
                        })),
                        extra,
                        cx,
                    )),
            );
        }
        if range.end < queue_len {
            list = list.child(div().h(px(QUEUE_ROW_HEIGHT * (queue_len - range.end) as f32)).flex_none());
        }
        let plc2 = pl.clone();
        let plc3 = pl.clone();
        let plc4 = pl.clone();
        let plc5 = pl.clone();
        let loop_queue = pl.read(cx).loop_queue;
        Some(
            div()
                .flex()
                .flex_col()
                .rounded_xl()
                .border_1()
                .border_color(p.border)
                .overflow_hidden()
                .mb_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .p_3()
                        // the panel's overflow_hidden clips to a rectangle, so the header rounds its own top corners
                        .rounded_t_xl()
                        .bg(p.surface)
                        .gap_2()
                        .child(
                            // a long title is cut short so the buttons stay in the panel
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(selectable_text("queue-title", title).text_base().font_weight(FontWeight::BOLD).text_color(p.text).truncate())
                                .child(div().text_xs().text_color(p.text2).child(format!("{} / {}", pos.map(|p| p + 1).unwrap_or(0), queue_len))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .child(
                                    icon_button("q-loop", "repeat", cx)
                                        .when(loop_queue, |b| b.text_color(p.accent))
                                        .tooltip(|window, cx| Tooltip::new(translate("Loop playlist")).build(window, cx))
                                        .on_click(move |_, _, cx| {
                                            plc5.update(cx, |p, cx| p.toggle_loop_queue(cx));
                                        }),
                                )
                                .child(icon_button("q-shuffle", "shuffle", cx).on_click(move |_, _, cx| {
                                    plc2.update(cx, |p, cx| p.shuffle_queue(cx));
                                }))
                                .child(
                                    icon_button("q-rm-watched", "list-x", cx)
                                        .tooltip(|window, cx| Tooltip::new(translate("Remove watched")).build(window, cx))
                                        .on_click(move |_, _, cx| {
                                            // the history table can be large: read it off the UI thread
                                            let plc = plc4.clone();
                                            cx.spawn(async move |cx| {
                                                let watched = crate::ui::blocking(move || store::watched_ids()).await;
                                                let _ = cx.update(|cx| {
                                                    let n = plc.update(cx, |p, cx| p.remove_watched(&watched, cx));
                                                    if n == 0 {
                                                        toast(cx, translate("No watched videos in the queue"));
                                                    } else {
                                                        toast(cx, tf!("Removed {0} watched videos", n));
                                                    }
                                                });
                                            })
                                            .detach();
                                        }),
                                )
                                .child(icon_button("q-clear", "x", cx).on_click(move |_, _, cx| {
                                    plc3.update(cx, |p, cx| p.clear_queue(cx));
                                })),
                        ),
                )
                .child(nested_scroll("queue-wrap", list))
                .into_any_element(),
        )
    }

    /// Music mode's "Now playing": the cover art (or the video) and what plays next,
    /// laid out like YouTube Music.
    fn render_now_playing(&mut self, cx: &mut Context<Self>) -> AnyElement {
        use crate::ui::music;
        let p = pal(cx);
        let ui = *cx.global::<UiState>();
        let m = music::state(cx);
        let (id, title, channel, queue, pos, feedback, feedback_serial) = {
            let r = self.player.read(cx);
            let (id, title, channel) = r
                .video
                .as_ref()
                .map(|v| (v.id.clone(), v.title.clone(), v.channel_name.clone()))
                .unwrap_or_else(|| (self.id.clone(), String::new(), String::new()));
            (id, title, channel, r.queue.clone(), r.queue_pos, r.keyboard_feedback(), r.feedback_serial())
        };
        let width = ui.content_width.max(px(320.));
        // the page area: the window minus the top bar, tab bar (when shown) and music bar
        let top_chrome = 56. + if ui.tab_bar_open { crate::ui::app::TAB_BAR_HEIGHT } else { 0. };
        let height = (ui.viewport.height - px(top_chrome + music::BAR_HEIGHT)).max(px(240.));
        let two_col = width > px(900.);
        let side_w = if two_col { px(440.) } else { width };
        let art_w = if two_col { width - side_w - px(48.) } else { width };
        let art_h = (height - px(48. + 56. + 72.)).max(px(64.));

        let segment = |label: &'static str, video: bool| {
            let active = m.video == video;
            div()
                .id(label)
                .px_4()
                .py_1()
                .rounded_full()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .when(active, |d| d.bg(p.chip_active_bg).text_color(p.chip_active_fg))
                .when(!active, |d| d.text_color(p.text2).hover(|s| s.text_color(p.text)))
                .child(translate(label).to_string())
                .on_click(move |_, _, cx| music::set_video(video, cx))
        };
        let toggle = div()
            .flex()
            .items_center()
            .gap_3()
            .child(div().flex().gap_1().p_1().rounded_full().bg(p.chip).child(segment("Song", false)).child(segment("Video", true)))
            // back to the regular watch page with comments and related videos
            .child(pill("music-leave", Some("x"), "Leave music mode", cx).on_click(|_, _, cx| music::set(false, cx)));
        let art = if m.video {
            let w = art_w.min(art_h * (16. / 9.));
            div().w(w).h(w * (9. / 16.)).rounded_xl().overflow_hidden().bg(black()).child(crate::ui::slot::player_slot(cx)).into_any_element()
        } else {
            let size = art_w.min(art_h).min(px(720.));
            let pl = self.player.clone();
            div()
                .id("music-cover")
                .relative()
                .size(size)
                .rounded_xl()
                .overflow_hidden()
                .bg(p.surface)
                .shadow_2xl()
                .cursor_pointer()
                .on_scroll(|ev, _, cx| music::scroll_volume(ev, cx))
                .on_click(move |_, _, cx| pl.update(cx, |p, cx| p.toggle_pause_with_feedback(cx)))
                .child(music::cover(&id, px(12.)))
                .children(crate::player::view::feedback_layers(feedback, feedback_serial, None, false))
                .into_any_element()
        };
        let left = div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_5()
            .w(art_w)
            .h(height - px(48.))
            .child(toggle)
            .child(art)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .max_w(art_w)
                    .child(div().text_xl().font_weight(FontWeight::BOLD).text_color(p.text).truncate().child(title))
                    .child(div().text_base().text_color(p.text2).truncate().child(channel)),
            );

        let source = self
            .info
            .ready()
            .and_then(|w| w.playlist.as_ref().map(|l| l.title.clone()))
            // the next song's page is still loading: the list it plays from is known
            .or_else(|| m.playlist_title.clone().filter(|(id, _)| self.playlist_id.as_ref() == Some(id)).map(|(_, t)| t))
            .unwrap_or_else(|| translate("Up next").to_string());
        let mut list = div().id("music-queue").flex().flex_col().flex_1().min_h_0().overflow_y_scroll();
        if queue.len() > 1 {
            for (i, v) in queue.iter().enumerate() {
                let current = pos == Some(i);
                let pl = self.player.clone();
                list = list.child(
                    div()
                        .id(("music-q", i))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_2()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(current, |d| d.bg(p.surface2))
                        .hover(move |s| s.bg(p.hover))
                        .on_click(move |_, _, cx| pl.update(cx, |p, cx| p.play_queue_index(i, cx)))
                        .child(
                            div()
                                .relative()
                                .size(px(48.))
                                .flex_none()
                                .rounded_sm()
                                .overflow_hidden()
                                .bg(p.surface)
                                .child(music::cover(&v.id, px(4.)))
                                .when(current, |d| {
                                    d.child(div().absolute().inset_0().bg(hsla(0., 0., 0., 0.5)).flex().items_center().justify_center().child(icon("audio-lines").size_5().text_color(white())))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.text).truncate().child(v.title.clone()))
                                .child(div().text_sm().text_color(p.text2).truncate().child(v.channel_name.clone())),
                        )
                        .children(v.duration_text.clone().map(|d| div().flex_none().text_sm().text_color(p.text2).child(d))),
                );
            }
        } else if let Some(w) = self.info.ready().cloned() {
            // nothing queued: YouTube's suggestions, as autoplay would take them
            list = list.child(self.render_related(&w.related, cx));
        } else {
            list = list.child(spinner(cx));
        }
        let right = div()
            .flex()
            .flex_col()
            .w(side_w)
            .h(height - px(48.))
            .flex_none()
            .child(
                div()
                    .flex()
                    .pb_2()
                    .mb_3()
                    .border_b_1()
                    .border_color(p.border)
                    .child(div().pb_2().border_b_2().border_color(p.text).text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(translate("Up next").to_uppercase())),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pb_3()
                    .child(div().text_xs().text_color(p.text2).child(translate("Playing from").to_string()))
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.text).truncate().child(source)),
            )
            .child(list);
        div()
            .size_full()
            .flex()
            .justify_center()
            .gap_12()
            .px_6()
            .pt_6()
            .when(!two_col, |d| d.flex_col().overflow_hidden())
            .child(left)
            .child(right)
            .into_any_element()
    }

    fn render_related(&self, related: &[Item], cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let s = store::settings_snapshot();
        if s.hide_related {
            return div().into_any_element();
        }
        let autoplay = s.autoplay_next;
        let width = s.up_next_thumbnail_width;
        let thumb_size = size(px(width as f32), px((width * 9 / 16) as f32));
        let mut col = div().flex().flex_col().gap_2().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pb_1()
                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(translate("Up next")))
                .when(s.show_related_autoplay, |d| d.child(
                    div()
                        .id("autoplay")
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(p.text2)
                        .cursor_pointer()
                        .child(translate("Autoplay"))
                        .child(
                            div()
                                .w(px(36.))
                                .h(px(14.))
                                .rounded_full()
                                .bg(if autoplay { p.text2 } else { p.hover })
                                .relative()
                                .child(div().absolute().top(px(-3.)).left(if autoplay { px(16.) } else { px(-2.) }).size(px(20.)).rounded_full().bg(if autoplay { p.text } else { p.text3 })),
                        )
                        .on_click(|_, _, cx| {
                            store::update_settings(|s| s.autoplay_next ^= true);
                            cx.refresh_windows();
                        }),
                )),
        );
        let mut shorts = Vec::new();
        for it in related {
            match it {
                Item::Video(v) if store::is_filtered(v, &s) => {}
                Item::Video(v) if v.is_short => shorts.push(v.clone()),
                Item::Video(v) => col = col.child(compact_row(v, thumb_size, false, None, Vec::new(), cx)),
                Item::Playlist(pl) => {
                    let id = pl.id.clone();
                    col = col.child(
                        div()
                            .id(SharedString::from(format!("rp-{}", pl.id)))
                            .flex()
                            .gap_2()
                            .p_1()
                            .cursor_pointer()
                            .on_click(move |_, window, cx| navigate(Route::Playlist(id.clone()), window, cx))
                            .child(playlist_thumb(pl.thumbnail.clone(), pl.video_count_text.clone(), thumb_size.width, thumb_size.height, cx).flex_none())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.text).text_ellipsis().line_clamp(2).child(pl.title.clone()))
                                    .when_some(pl.channel_name.clone(), |d, c| d.child(div().text_xs().text_color(p.text2).child(c))),
                            ),
                    );
                }
                Item::Channel(_) => {}
            }
        }
        if !shorts.is_empty() && !s.hide_shorts {
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .py_2()
                    .child(div().flex().items_center().gap_2().child(icon("zap").text_color(p.accent)).child(div().font_weight(FontWeight::SEMIBOLD).child("Shorts")))
                    .child(div().flex().gap_2().overflow_hidden().children(shorts.iter().take(3).map(|v| shorts_card(v, px(126.), cx)))),
            );
        }
        if self.related_more_loading {
            col = col.child(spinner(cx));
        }
        col.into_any_element()
    }
}

impl Render for WatchPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::perf::add(&crate::perf::PAGE_RENDERS, 1);
        let p = pal(cx);
        let ui = *cx.global::<UiState>();
        let settings = store::settings_snapshot();
        let theater = settings.theater_mode;
        // infinite scroll: comments, then related
        if near_bottom(&self.scroll, 600.0) {
            // folded comments don't load more: Up Next is what's at the bottom then
            let comments_shown = !self.narrow || self.comments_open;
            if let (Some(Load::Ready(c)), true) = (&self.comments, comments_shown) {
                if let (Some(tok), false) = (c.continuation.clone(), self.comments_more_loading) && c.comments.len() < WATCH_COMMENTS_KEEP {
                    self.comments_more_loading = true;
                    let t = tok.clone();
                    cx.defer_in_entity(move |this, cx| this.load_comments(t, true, cx));
                }
            }
            let has_rel = self.info.ready().map(|w| w.related_continuation.is_some()).unwrap_or(false);
            if has_rel && !self.related_more_loading {
                self.related_more_loading = true;
                cx.defer_in_entity(|this, cx| this.load_more_related(cx));
            }
        }
        if ui.fullscreen {
            let has_chat = self.chat.is_some() && self.info.ready().is_some_and(|w| w.live_chat.is_some());
            if !has_chat {
                return div().size_full().bg(black()).child(crate::ui::slot::player_slot(cx)).into_any_element();
            }
            let chat_open = self.fullscreen_chat;
            let chat_panel = if chat_open {
                if let Some(c) = &mut self.chat {
                    c.hidden = false;
                }
                self.render_chat(Some(ui.viewport.height - px(16.)), window, cx)
            } else {
                None
            };
            return div()
                .size_full()
                .bg(black())
                .flex()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .relative()
                        .child(crate::ui::slot::player_slot(cx))
                        .child(
                            div()
                                .id("fs-chat-toggle")
                                .absolute()
                                .top_3()
                                .right_3()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .px_3()
                                .py_1p5()
                                .rounded_full()
                                .bg(hsla(0., 0., 0., 0.55))
                                .border_1()
                                .border_color(hsla(0., 0., 1., 0.2))
                                .text_xs()
                                .text_color(white())
                                .cursor_pointer()
                                .hover(|s| s.bg(hsla(0., 0., 0., 0.8)))
                                .child(icon("message-square").size_3p5().text_color(white()))
                                .child(translate(if chat_open { "Hide chat" } else { "Live chat" }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.fullscreen_chat = !this.fullscreen_chat;
                                    cx.notify();
                                })),
                        ),
                )
                .when_some(chat_panel, |d, panel| {
                    d.child(div().w(px(340.)).h_full().flex_none().bg(p.bg).p_2().child(panel))
                })
                .into_any_element();
        }
        if crate::ui::music::on(cx) {
            return self.render_now_playing(cx);
        }
        let vp = ui.viewport;
        let avail = vp.width - px(48.);
        let side_w = px(402.);
        let two_col = avail > px(1000.);
        self.narrow = !two_col;
        // the main column grows with the window, as long as the player still fits
        // below the top bar with the start of the title showing (#230)
        let max_primary = ((vp.height - px(56. + 120.)) * (16. / 9.)).max(px(1280.));
        let primary_w = if two_col { (avail - side_w - px(24.)).min(max_primary) } else { avail };
        let full_height = theater && settings.theater_full_height;
        let player_h = if theater {
            (vp.width * (9. / 16.)).min(vp.height - px(56. + 120.))
        } else {
            primary_w * (9. / 16.)
        };
        let info = match &self.info {
            Load::Ready(w) => Some(w.clone()),
            _ => None,
        };
        let primary_info: AnyElement = match (&self.info, &info) {
            (_, Some(w)) => {
                let i = self.render_info(w, cx);
                let c = if !two_col && !self.comments_open { self.render_comments_card(w, cx) } else { self.render_comments(w, cx) };
                div().flex().flex_col().child(i).child(c).into_any_element()
            }
            (Load::Error(e), _) => selectable_text("watch-err", tf!("Could not load video details: {0}", e)).py_4().text_color(p.text2).into_any_element(),
            _ => spinner(cx).into_any_element(),
        };
        let chapters_panel = self.render_chapters_panel(cx);
        let queue_panel = self.render_queue_panel(window, cx);
        let chat_panel = self.render_chat((two_col && !theater).then_some(player_h), window, cx);
        let related = if let Some(w) = info.as_ref() {
            Some(self.render_related(&w.related, cx))
        } else {
            self.related_preview.as_ref().map(|cached| self.render_related(&cached.items, cx))
        };
        let secondary = div()
            .flex()
            .flex_col()
            .w(if two_col { side_w } else { avail })
            .flex_none()
            .children(chapters_panel)
            .children(chat_panel)
            .children(queue_panel)
            .children(related);
        // ambient mode: a soft glow in the picture's colours around the player
        let glow = (!theater && settings.ambient_mode)
            .then(|| crate::player::controller::player(cx).read(cx).ambient)
            .flatten()
            .map(|c| {
                let mut h: Hsla = c.into();
                h.a = if pal(cx).dark { 0.55 } else { 0.35 };
                h
            });
        let player_box = div()
            .w(if theater { vp.width } else { primary_w })
            .h(player_h)
            .flex_none()
            .when(theater, |d| d.bg(black()))
            .when(!theater, |d| d.rounded_xl().overflow_hidden())
            .when(full_height, |d| d.w_full().h_full())
            .when_some(glow, |d, color| {
                d.shadow(vec![BoxShadow { color, offset: point(px(0.), px(0.)), blur_radius: px(90.), spread_radius: px(12.), inset: false }])
            })
            .child(crate::ui::slot::player_slot(cx));

        let body = if theater {
            return page_scroll("watch-scroll", &self.scroll)
                .flex_col()
                .child(player_box)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .gap_6()
                        .px_6()
                        .pb_24()
                        .when(!two_col, |d| d.flex_col())
                        .child(div().w(primary_w).flex_none().child(primary_info))
                        .child(div().pt_3().child(secondary)),
                )
                .into_any_element();
        } else {
            div()
                .flex()
                .justify_center()
                .gap_6()
                .px_6()
                .pt_6()
                .pb_24()
                .when(!two_col, |d| d.flex_col())
                .child(div().flex().flex_col().w(primary_w).flex_none().child(player_box).child(primary_info))
                .child(secondary)
        };
        page_scroll("watch-scroll", &self.scroll).child(body).into_any_element()
    }
}

/// The like (`value` 1) or dislike (-1) thumb, solid when it's the rating, as on
/// youtube.com. The one just clicked tilts and pops once (`pop`: the rating
/// clicked and a click count that restarts the animation).
pub(crate) fn rating_icon(value: i8, rating: i8, pop: (i8, u64), color: Hsla, icon_size: Pixels) -> AnyElement {
    let on = rating == value;
    let name = match (value, on) {
        (1, true) => "thumbs-up-fill",
        (1, false) => "thumbs-up",
        (_, true) => "thumbs-down-fill",
        (_, false) => "thumbs-down",
    };
    let thumb = icon(name).size(icon_size).text_color(color);
    if !on || pop.0 != value || pop.1 == 0 {
        return thumb.into_any_element();
    }
    // up for a like, down for a dislike: a tilt toward the thumb and back, with a
    // quick swell
    let tilt = if value == 1 { -0.35 } else { 0.35 };
    thumb
        .with_animation(
            (if value == 1 { "like-pop" } else { "dislike-pop" }, pop.1),
            Animation::new(std::time::Duration::from_millis(420)).with_easing(ease_in_out),
            move |thumb, t| {
                let swell = (std::f32::consts::PI * t).sin();
                let scale = 1.0 + 0.3 * swell;
                thumb.with_transformation(Transformation::scale(size(scale, scale)).with_rotation(radians(tilt * swell)))
            },
        )
        .into_any_element()
}

/// The video autoplay goes on to: the first of "Up next" that isn't a Short, a
/// live stream or filtered out.
pub(crate) fn autoplay_candidate(related: &[Item], s: &store::Settings) -> Option<VideoItem> {
    related
        .iter()
        .filter_map(|i| i.as_video())
        .find(|v| !v.is_short && !v.is_live && !store::is_filtered(v, s))
        .cloned()
}

/// Autoplay in the mini player, like youtube.com: the next video starts there and
/// the open page stays. Its own "Up next" is fetched in the background, so the
/// one after it follows too.
pub(crate) fn play_in_mini_player(playback: Entity<Player>, video: VideoItem, cx: &mut App) {
    store::history_add(&video);
    playback.update(cx, |p, cx| {
        p.reset_queue();
        p.play(video.clone(), None, cx);
    });
    let id = video.id.clone();
    cx.spawn(async move |cx| {
        let Ok(w) = blocking(move || innertube::watch_page(&id, None)).await else { return };
        let _ = cx.update(|cx| {
            let next = autoplay_candidate(&w.related, &store::settings_snapshot());
            playback.update(cx, |p, cx| {
                if p.video.as_ref().is_some_and(|v| v.id == w.id) {
                    p.autoplay_next = next;
                    cx.notify();
                }
            });
        });
    })
    .detach();
}

/// A like or dislike count, exact below a million (with separators) so that
/// voting visibly moves it.
fn vote_count(n: u64) -> String {
    if n >= 1_000_000 {
        return compact_number(n);
    }
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Likes / dislikes a video locally and on the signed-in account.
pub(crate) fn set_rating(id: &str, r: i8, cx: &mut App) {
    if crate::incognito::active() {
        toast(cx, translate("Turn off Incognito to like or dislike videos"));
        return;
    }
    store::set_rating(id, r);
    if crate::api::auth::signed_in() {
        let id = id.to_string();
        let kind = match r {
            1 => "like",
            -1 => "dislike",
            _ => "removelike",
        };
        cx.spawn(async move |cx| {
            if blocking(move || crate::api::auth::like(&id, kind)).await.is_err() {
                let _ = cx.update(|cx| toast(cx, translate("Couldn't update the rating on your YouTube account")));
            }
        })
        .detach();
    }
    cx.refresh_windows();
}

/// One branch of a comment thread: the child hangs off the line that comes down
/// from the parent's avatar (`avatar` px wide) with a rounded elbow; the line runs
/// on past every child but the last.
pub(crate) fn thread_branch(child: AnyElement, last: bool, avatar: f32, line: Hsla) -> AnyElement {
    let x = avatar / 2.0 - 1.0;
    let indent = avatar + 16.0;
    div()
        .relative()
        .pt_3()
        .pl(px(indent))
        .when(!last, |d| d.child(div().absolute().left(px(x)).top_0().bottom_0().w(px(2.)).bg(line)))
        .child(
            div()
                .absolute()
                .left(px(x))
                .top_0()
                .w(px(indent - x - 4.0))
                .h(px(24.))
                .border_l_2()
                .border_b_2()
                .rounded_bl(px(12.))
                .border_color(line),
        )
        .child(child)
        .into_any_element()
}

pub(crate) fn reply_count_label(count: &str) -> String {
    if count == "1" {
        tf!("{0} reply", count)
    } else {
        tf!("{0} replies", count)
    }
}

/// For each reply, the earlier reply it answers: YouTube keeps replies flat and
/// starts an answer with "@name", so a reply opening with the name of someone who
/// replied before it hangs under that person's latest reply. Nesting stops a few
/// levels deep (deeper answers sit beside the reply they answer).
pub(crate) fn reply_parents(list: &[Comment]) -> Vec<Option<usize>> {
    const MAX_DEPTH: usize = 3;
    let norm = |s: &str| s.trim().trim_start_matches('@').to_lowercase();
    let mut parents: Vec<Option<usize>> = Vec::with_capacity(list.len());
    let mut depth: Vec<usize> = Vec::with_capacity(list.len());
    for (i, c) in list.iter().enumerate() {
        let text = c.text.trim_start();
        let parent = text
            .strip_prefix('@')
            .and_then(|t| t.split(|ch: char| ch.is_whitespace()).next())
            .map(|name| name.trim_end_matches(|ch: char| matches!(ch, ',' | ':' | '.' | '!' | '?')).to_lowercase())
            .filter(|name| !name.is_empty())
            .and_then(|name| (0..i).rev().find(|&j| norm(&list[j].author) == name && list[j].author != c.author));
        let parent = parent.map(|mut j| {
            while depth[j] >= MAX_DEPTH {
                j = parents[j].expect("deep replies have parents");
            }
            j
        });
        depth.push(parent.map(|j| depth[j] + 1).unwrap_or(1));
        parents.push(parent);
    }
    parents
}

#[cfg(test)]
mod tests {
    use super::{Comment, reply_parents};
    fn c(author: &str, text: &str) -> Comment {
        Comment { author: author.into(), text: text.into(), ..Default::default() }
    }
    #[test]
    fn replies_nest_under_the_reply_they_answer() {
        let list = vec![
            c("@ann", "first"),
            c("@bob", "@ann agreed"),
            c("@cat", "unrelated"),
            c("@ann", "@bob, thanks"),
            c("@dan", "@nobody hi"),
            c("@bob", "@ann np"),
            c("@ann", "@bob ok"),
        ];
        let p = reply_parents(&list);
        // index 3 is already three levels deep, so answers to it sit beside it
        assert_eq!(p, vec![None, Some(0), None, Some(1), None, Some(1), Some(1)]);
    }
}

fn channel_menu_items(channel: &ChannelItem, subscribed: bool) -> Vec<crate::ui::app::MenuItem> {
    let mut items = Vec::with_capacity(5);
    if !channel.id.is_empty() {
        let open_id = channel.id.clone();
        items.push(crate::ui::app::MenuItem::new("app-window", translate("Open in new tab"), move |window, cx| {
            open_in_new_tab(Route::Channel(open_id.clone()), false, window, cx);
        }));
    }
    let name = channel.name.clone();
    items.push(crate::ui::app::MenuItem::new("copy", translate("Copy channel name"), move |_, cx| {
        copy_text_to_clipboard(name.clone(), cx);
    }));
    if !channel.id.is_empty() {
        let copy_id = channel.id.clone();
        items.push(crate::ui::app::MenuItem::new("link", translate("Copy channel link"), move |_, cx| {
            copy_to_clipboard(format!("https://www.youtube.com/channel/{copy_id}"), cx);
        }));
        let yt_id = channel.id.clone();
        items.push(crate::ui::app::MenuItem::new("globe", translate("Open on YouTube"), move |_, _| {
            let _ = open::that(format!("https://www.youtube.com/channel/{yt_id}"));
        }));
        let sub_ch = channel.clone();
        let (sub_icon, sub_label) = if subscribed {
            ("user-minus", translate("Unsubscribe"))
        } else {
            ("user-plus", translate("Subscribe"))
        };
        items.push(crate::ui::app::MenuItem::new(sub_icon, sub_label, move |_, cx| {
            if crate::incognito::active() {
                toast(cx, translate("Turn off Incognito to subscribe to channels"));
                return;
            }
            set_subscribed(&sub_ch, !subscribed, cx);
        }));
    }
    items
}

#[derive(Debug, PartialEq, Eq)]
enum QueueScrollAction {
    None,
    DeferUntilLaidOut,
    ScrollTo(usize),
}

const QUEUE_ROW_HEIGHT: f32 = 110.0;
const QUEUE_OVERSCAN_ROWS: usize = 3;

/// Returns a bounded queue panel window around the current scroll position.
fn queue_virtual_range(total: usize, scroll_top: f32, viewport_height: f32) -> std::ops::Range<usize> {
    if total == 0 {
        return 0..0;
    }
    let first = (scroll_top.max(0.0) / QUEUE_ROW_HEIGHT).floor() as usize;
    let visible_count = (viewport_height.max(0.0) / QUEUE_ROW_HEIGHT).ceil() as usize + 1;
    let start = first.saturating_sub(QUEUE_OVERSCAN_ROWS).min(total - 1);
    let end = first.saturating_add(visible_count).saturating_add(QUEUE_OVERSCAN_ROWS).min(total);
    start..end.max(start + 1)
}

fn queue_scroll_action(pos: Option<usize>, scrolled_to: Option<usize>, laid_out: bool, pending: bool) -> QueueScrollAction {
    let Some(i) = pos.filter(|i| scrolled_to != Some(*i)) else {
        return QueueScrollAction::None;
    };
    if laid_out {
        QueueScrollAction::ScrollTo(i.saturating_sub(1))
    } else if pending {
        QueueScrollAction::None
    } else {
        QueueScrollAction::DeferUntilLaidOut
    }
}

/// YouTube sends only a window of a playlist with each video (about 20 before it
/// and 80 after). Replacing the queue with that window cut long playlists short
/// and dropped the rest of a queue, so the window is merged in instead: a queue
/// that already has this video keeps its order and gains the window's later
/// videos it lacks, at its end; otherwise the window becomes the queue.
/// Returns `true` when the window replaced the queue.
fn merge_playlist_window(queue: &mut Vec<VideoItem>, pos: &mut Option<usize>, window: &[VideoItem], current: &str) -> bool {
    let Some(at) = queue.iter().position(|v| v.id == current) else {
        *queue = window.to_vec();
        *pos = queue.iter().position(|v| v.id == current);
        return true;
    };
    *pos = Some(at);
    let known: std::collections::HashSet<String> = queue.iter().map(|v| v.id.clone()).collect();
    let later = window.iter().skip_while(|v| v.id != current).skip(1).filter(|v| !known.contains(&v.id)).cloned();
    queue.extend(later.collect::<Vec<_>>());
    false
}

#[cfg(test)]
mod queue_merge_tests {
    use super::*;

    fn vids(ids: std::ops::Range<u32>) -> Vec<VideoItem> {
        ids.map(|i| VideoItem { id: i.to_string(), ..Default::default() }).collect()
    }

    #[::core::prelude::v1::test]
    fn a_window_extends_a_long_queue() {
        let mut q = vids(0..300);
        let mut pos = None;
        assert!(!merge_playlist_window(&mut q, &mut pos, &vids(279..378), "299"));
        assert_eq!(pos, Some(299));
        assert_eq!(q.len(), 378);
        assert_eq!(q[300].id, "300");
    }

    #[::core::prelude::v1::test]
    fn a_window_never_shrinks_the_queue() {
        let mut q = vids(0..10);
        let mut pos = None;
        assert!(!merge_playlist_window(&mut q, &mut pos, &vids(3..5), "4"));
        assert_eq!((q.len(), pos), (10, Some(4)));
    }

    #[::core::prelude::v1::test]
    fn a_new_playlist_replaces_the_queue() {
        let mut q = vids(0..10);
        let mut pos = None;
        assert!(merge_playlist_window(&mut q, &mut pos, &vids(50..60), "55"));
        assert_eq!((q.len(), pos), (10, Some(5)));
        assert_eq!(q[0].id, "50");
    }

    #[::core::prelude::v1::test]
    fn queue_scroll_waits_for_first_layout_and_preserves_restored_position() {
        // Fresh page before layout defers once instead of firing a no-op scroll.
        assert_eq!(queue_scroll_action(Some(50), None, false, false), QueueScrollAction::DeferUntilLaidOut);
        assert_eq!(queue_scroll_action(Some(50), None, false, true), QueueScrollAction::None);
        // Once laid out, scrolls to one row above the active track.
        assert_eq!(queue_scroll_action(Some(50), None, true, false), QueueScrollAction::ScrollTo(49));
        assert_eq!(queue_scroll_action(Some(0), None, true, false), QueueScrollAction::ScrollTo(0));
        // Clicking an item with restored scroll or appending items keeps scroll steady.
        assert_eq!(queue_scroll_action(Some(50), Some(50), false, false), QueueScrollAction::None);
        assert_eq!(queue_scroll_action(Some(50), Some(50), true, false), QueueScrollAction::None);
        // Changing position (e.g. shuffle) scrolls to the new position.
        assert_eq!(queue_scroll_action(Some(12), Some(50), true, false), QueueScrollAction::ScrollTo(11));
    }

    #[::core::prelude::v1::test]
    fn queue_panel_virtualizes_large_queues_at_the_top_and_middle() {
        let top = queue_virtual_range(10_000, 0.0, 400.0);
        assert_eq!(top.start, 0);
        assert!(top.len() <= 12);
        assert!(top.len() >= 8);

        let middle = queue_virtual_range(10_000, 55_000.0, 400.0);
        assert!(middle.start > 490);
        assert!(middle.start < 510);
        assert!(middle.len() <= 12);
        assert!(middle.end < 550);
    }

    #[::core::prelude::v1::test]
    fn queue_panel_virtualization_clamps_at_the_end_and_keeps_short_queues() {
        let end = queue_virtual_range(30, 100_000.0, 400.0);
        assert_eq!(end.end, 30);
        assert!(end.start < 30);
        assert_eq!(queue_virtual_range(4, 0.0, 400.0), 0..4);
        assert_eq!(queue_virtual_range(0, 0.0, 400.0), 0..0);
    }

    #[::core::prelude::v1::test]
    fn channel_context_menu_puts_open_in_new_tab_first() {
        let ch = ChannelItem { id: "UC123".into(), name: "Example".into(), ..Default::default() };
        let open_label = translate("Open in new tab");
        let labels = |subscribed| {
            channel_menu_items(&ch, subscribed)
                .into_iter()
                .map(|i| i.label.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(false), vec![
            &*open_label,
            &*translate("Copy channel name"),
            &*translate("Copy channel link"),
            &*translate("Open on YouTube"),
            &*translate("Subscribe"),
        ]);
        assert_eq!(labels(true), vec![
            &*open_label,
            &*translate("Copy channel name"),
            &*translate("Copy channel link"),
            &*translate("Open on YouTube"),
            &*translate("Unsubscribe"),
        ]);
        let nameless = ChannelItem { name: "Example".into(), ..Default::default() };
        assert_eq!(
            channel_menu_items(&nameless, false)
                .into_iter()
                .map(|i| i.label.to_string())
                .collect::<Vec<_>>(),
            vec![&*translate("Copy channel name")],
        );
    }
}


#[cfg(test)]
mod share_timestamp_tests {
    use super::format_share_timestamp;

    #[test]
    fn numeric_timestamp_is_the_default_format() {
        assert_eq!(format_share_timestamp(125, false), "125");
    }

    #[test]
    fn readable_timestamp_uses_minutes_and_padded_seconds() {
        assert_eq!(format_share_timestamp(125, true), "2m05s");
    }

    #[test]
    fn readable_timestamp_includes_hours_when_needed() {
        assert_eq!(format_share_timestamp(3725, true), "1h02m05s");
    }
}


impl Drop for WatchPage {
    fn drop(&mut self) {
        save_watch_warm_snapshot(self);
    }
}


#[cfg(test)]
mod watch_warm_cache_tests {
    use super::{watch_warm_is_fresh, WATCH_WARM_TTL};
    use std::time::{Duration, Instant};

    #[test]
    fn warm_watch_snapshot_expires_at_sixty_seconds() {
        let saved = Instant::now();
        assert!(watch_warm_is_fresh(saved, saved + WATCH_WARM_TTL - Duration::from_millis(1)));
        assert!(!watch_warm_is_fresh(saved, saved + WATCH_WARM_TTL));
    }
}
