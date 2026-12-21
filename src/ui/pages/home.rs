use crate::api::innertube::{self, EXPLORE};
use crate::i18n::{t, tf};
use crate::api::types::*;
use crate::store;
use crate::ui::cards::*;
use crate::ui::widgets::*;
use crate::ui::*;
use std::sync::Arc;

/// Marks continuations of the signed-in home feed (they need the TV client).
const ACCOUNT: &str = "acct:";
/// Continuation of the account's music picks.
const MUSIC: &str = "music:";
/// The chip of the "Music" explore page.
const MUSIC_CHIP: usize = 1;
/// Marks continuations of the home feed loaded with the browser sign-in.
const WEB: &str = "web:";

/// Videos at the top of the last home load. A refresh moves them down so it
/// actually shows something new (YouTube returns much the same first page).
static LAST_TOP: parking_lot::Mutex<Vec<String>> = parking_lot::Mutex::new(Vec::new());

fn freshen(items: Vec<Item>) -> Vec<Item> {
    use rand::seq::SliceRandom;
    let last: std::collections::HashSet<String> = LAST_TOP.lock().iter().cloned().collect();
    let id = |i: &Item| if let Item::Video(v) = i { Some(v.id.clone()) } else { None };
    let (mut fresh, mut seen): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|i| id(i).map(|x| !last.contains(&x)).unwrap_or(true));
    let mut rng = rand::rng();
    // keep the feed's rough order but mix it within small windows
    for chunk in fresh.chunks_mut(8) {
        chunk.shuffle(&mut rng);
    }
    seen.shuffle(&mut rng);
    fresh.append(&mut seen);
    *LAST_TOP.lock() = fresh.iter().take(24).filter_map(id).collect();
    fresh
}

#[path = "home_cache.rs"]
mod home_cache;

/// The "Recently uploaded" chip (after All and the Explore categories).
const RECENT: usize = usize::MAX;
/// How far back "Recently uploaded" reaches.
const RECENT_DAYS: i64 = 14;

/// Videos from the Home feed and the subscriptions uploaded in the last two
/// weeks, newest first, like youtube.com's "Recently uploaded" chip.
fn recently_uploaded() -> anyhow::Result<Vec<Item>> {
    let mut videos: Vec<VideoItem> = Vec::new();
    let mut add = |p: anyhow::Result<Page>| {
        if let Ok(p) = p {
            videos.extend(p.items.into_iter().filter_map(|i| if let Item::Video(v) = i { Some(v) } else { None }));
        }
    };
    // the personal Home feed, two pages of it, from whichever sign-in there is
    if crate::api::web::connected() {
        let first = crate::api::web::home();
        let next = first.as_ref().ok().and_then(|p| p.continuation.clone());
        add(first);
        if let Some(t) = next {
            add(crate::api::web::browse_continue(&t));
        }
    } else if crate::api::auth::signed_in() {
        let first = crate::api::auth::home();
        let next = first.as_ref().ok().and_then(|p| p.continuation.clone());
        add(first);
        if let Some(t) = next {
            add(crate::api::auth::browse_continue(&t));
        }
    } else if crate::recommend::available() {
        add(Ok(Page { items: crate::recommend::for_you(), continuation: None }));
    }
    // new uploads from the subscriptions
    if crate::api::auth::signed_in() {
        add(crate::api::auth::subscriptions_feed());
    }
    if !crate::incognito::active() && !store::subscriptions().is_empty() {
        let (feed, _) = crate::feed::cached_feed(None);
        videos.extend(feed.into_iter().take(150));
    }
    let since = crate::api::json::now() - RECENT_DAYS * 86400;
    let mut seen = std::collections::HashSet::new();
    let mut recent: Vec<(i64, VideoItem)> = videos
        .into_iter()
        .filter(|v| !v.is_short && !v.is_upcoming && !v.is_live)
        .filter_map(|v| {
            let ts = v.published_ts.or_else(|| v.published_text.as_deref().and_then(crate::api::json::parse_relative_time))?;
            (ts >= since && seen.insert(v.id.clone())).then_some((ts, v))
        })
        .collect();
    if recent.is_empty() {
        anyhow::bail!("{}", tf!("No videos from the last {0} days in your feed yet. Sign in or subscribe to some channels to fill this up.", RECENT_DAYS));
    }
    recent.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(recent
        .into_iter()
        .take(120)
        .map(|(ts, mut v)| {
            // a saved feed keeps the "2 days ago" it was fetched with; say it from
            // the upload time instead, so the dates match the order
            v.published_text = Some(crate::api::json::relative_from_ts(ts));
            Item::Video(v)
        })
        .collect())
}

pub struct HomePage {
    chip: usize,
    items: Load<Arc<Vec<HomeFeedEntry>>>,
    resident_cache: Arc<parking_lot::Mutex<store::FeedVideoResidentCache>>,
    feed_namespace: Option<String>,
    continuation: Option<String>,
    loading_more: bool,
    scroll: ListState,
    chip_scroll: ScrollHandle,
    rows: Arc<Vec<FeedRow>>,
    row_size: (Pixels, Pixels),
    serial: u64,
    feed_hidden: bool,
    /// redraws the music mode button when the mode changes elsewhere
    _music: Subscription,
}

#[derive(PartialEq)]
enum FeedRow {
    Cards { indices: Vec<usize>, gap: Pixels },
    Shorts { indices: Vec<usize>, gap: Pixels },
    Loading { gap: Pixels },
    End,
}

fn feed_rows(items: &[HomeFeedEntry], settings: &store::Settings, columns: usize, width: Pixels, rem: Pixels, cx: &App) -> Vec<FeedRow> {
    let shorts_count = ((f32::from(width + rem) / f32::from(px(200.) + rem)).ceil() as usize).clamp(1, 8);
    let row_gap = grid_row_gap();
    let section_gap = rem * 2.0;
    let mut cards = Vec::new();
    let mut shorts = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if let Some(video) = item.video_metadata() {
            if store::is_filtered_metadata(video, settings) || (settings.hide_watched_in_feed && is_watched(&video.id, cx)) {
                continue;
            }
            if video.is_short {
                if !settings.hide_shorts && shorts.len() < shorts_count {
                    shorts.push(index);
                }
                continue;
            }
        }
        // a blocked channel's card leaves the feed like its videos do (#267)
        if matches!(item, HomeFeedEntry::Channel(channel) if store::is_blocked_channel(&channel.id, settings)) {
            continue;
        }
        cards.push(index);
    }

    // about 12 cards before the Shorts shelf, in whole rows: 12 leaves a ragged
    // third row at 5 or 7 columns (#480)
    let columns = columns.max(1);
    let split = cards.len().min(12usize.div_ceil(columns) * columns);
    let (first, rest) = cards.split_at(split);
    let mut rows = Vec::new();
    for (index, row) in first.chunks(columns).enumerate() {
        let gap = if index + 1 < first.len().div_ceil(columns) {
            row_gap
        } else if !shorts.is_empty() || !rest.is_empty() {
            section_gap
        } else {
            px(0.)
        };
        rows.push(FeedRow::Cards { indices: row.to_vec(), gap });
    }
    if !shorts.is_empty() {
        rows.push(FeedRow::Shorts { indices: shorts, gap: if rest.is_empty() { px(0.) } else { section_gap } });
    }
    for (index, row) in rest.chunks(columns).enumerate() {
        let gap = if index + 1 < rest.len().div_ceil(columns) { row_gap } else { px(0.) };
        rows.push(FeedRow::Cards { indices: row.to_vec(), gap });
    }
    rows
}


/// Store full video models outside the Home page state and return compact entries.
/// The full models are temporary here; only metadata survives in the page's Vec.
fn compact_home_items(items: Vec<Item>, namespace: Option<&str>) -> Vec<HomeFeedEntry> {
    let mut compact = Vec::with_capacity(items.len());
    let mut full_videos = Vec::new();
    for item in items {
        match item {
            Item::Video(video) => {
                compact.push(HomeFeedEntry::Video(FeedVideoMetadata::from_video(&video)));
                full_videos.push(video);
            }
            other => compact.push(HomeFeedEntry::from_item(other)),
        }
    }
    if let Some(namespace) = namespace {
        if !full_videos.is_empty() {
            let _ = store::feed_video_cache_put(namespace, &full_videos);
        }
    }
    compact
}

fn hydrate_home_item(
    entry: &HomeFeedEntry,
    namespace: Option<&str>,
    resident_cache: &parking_lot::Mutex<store::FeedVideoResidentCache>,
) -> Item {
    match entry {
        HomeFeedEntry::Video(metadata) => {
            let full = namespace
                .and_then(|namespace| resident_cache.lock().get(namespace, &metadata.id))
                .map(|video| video.as_ref().clone());
            HomeFeedEntry::Video(metadata.clone()).into_item(full)
        }
        _ => entry.clone().into_item(None),
    }
}

fn render_feed_row(
    row: &FeedRow,
    items: &[HomeFeedEntry],
    card_width: Pixels,
    namespace: Option<&str>,
    resident_cache: &parking_lot::Mutex<store::FeedVideoResidentCache>,
    cx: &mut App,
) -> AnyElement {
    match row {
        FeedRow::Cards { indices, gap } => {
            let cards = indices.iter().map(|&index| {
                let item = hydrate_home_item(&items[index], namespace, resident_cache);
                grid_item(&item, card_width, true, cx)
            }).collect();
            grid(cards, card_width).flex_nowrap().pb(*gap).into_any_element()
        }
        FeedRow::Shorts { indices, gap } => {
            let p = pal(cx);
            let cards = indices.iter().filter_map(|&index| {
                match hydrate_home_item(&items[index], namespace, resident_cache) {
                    Item::Video(video) => Some(shorts_card(&video, px(200.), cx)),
                    _ => None,
                }
            }).collect::<Vec<_>>();
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap_4()
                .pb(*gap)
                .child(div().flex().items_center().gap_2().child(icon("zap").text_color(p.accent)).child(section_title("Shorts", cx)))
                .child(div().flex().gap_4().overflow_hidden().children(cards))
                .into_any_element()
        }
        FeedRow::Loading { gap } => div().pb(*gap).child(spinner(cx)).into_any_element(),
        FeedRow::End => end_of_feed_note(cx),
    }
}

impl HomePage {
    pub fn new(chip: usize, force_refresh: bool, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut s = Self {
            chip,
            items: Load::Loading,
            resident_cache: Arc::new(parking_lot::Mutex::new(store::FeedVideoResidentCache::default())),
            feed_namespace: None,
            continuation: None,
            loading_more: false,
            // Prepare a little beyond the viewport so normal downward scrolling
            // reveals thumbnails that have already started loading.
            scroll: ListState::new(0, ListAlignment::Top, px(420.)),
            chip_scroll: ScrollHandle::new(),
            rows: Arc::default(),
            row_size: (px(0.), px(0.)),
            serial: 0,
            feed_hidden: false,
            _music: cx.observe_global::<crate::ui::music::MusicMode>(|this, cx| {
                if this.chip == MUSIC_CHIP {
                    cx.notify();
                }
            }),
        };
        s.load_with_force(force_refresh, cx);
        s
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.load_with_force(false, cx);
    }

    fn load_with_force(&mut self, force_refresh: bool, cx: &mut Context<Self>) {
        self.resident_cache.lock().clear();
        let namespace = home_cache::feed_namespace(self.chip);
        self.feed_namespace = namespace.clone();
        self.items = Load::Loading;
        self.continuation = None;
        self.loading_more = false;
        self.scroll.reset(0);
        self.rows = Arc::default();
        self.serial += 1;
        let serial = self.serial;
        let chip = self.chip;
        self.feed_hidden = chip == 0 && store::settings_snapshot().hide_home_feed;
        if self.feed_hidden {
            cx.notify();
            return;
        }
        // Reuse a fresh disk cache across navigation and restarts. Explicit refreshes bypass it.
        if chip == 0 && !force_refresh {
            if let Some(namespace) = namespace.as_deref() {
                if let Some((items, continuation)) = home_cache::cached_home(namespace) {
                    self.items = Load::Ready(Arc::new(items));
                    self.continuation = continuation;
                    cx.notify();
                    return;
                }
            }
        }
        let namespace_for_fetch = namespace.clone();
        cx.spawn(async move |this, cx| {
            let res = blocking(move || -> anyhow::Result<(Vec<HomeFeedEntry>, Option<String>)> {
                if chip == 0 && crate::api::web::connected() {
                    // the account's home feed exactly as youtube.com builds it
                    for _ in 0..2 {
                        match crate::api::web::home() {
                            Ok(p) if !p.items.is_empty() => {
                                let items = compact_home_items(freshen(p.items), namespace_for_fetch.as_deref());
                                return Ok((items, p.continuation.map(|c| format!("{WEB}{c}"))));
                            }
                            _ => std::thread::sleep(std::time::Duration::from_millis(400)),
                        }
                    }
                }
                if chip == 0 && crate::api::auth::signed_in() {
                    // YouTube's own recommendations for the account (a failed request is
                    // retried once before falling back, so the feed stays personal)
                    let home = crate::api::auth::home().ok().filter(|p| !p.items.is_empty()).or_else(|| {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                        crate::api::auth::home().ok()
                    });
                    if let Some(p) = home {
                        if !p.items.is_empty() {
                            // shown as soon as the first page is in; the next page loads
                            // when scrolling, instead of making the start wait for it
                            let items = compact_home_items(freshen(p.items), namespace_for_fetch.as_deref());
                            return Ok((items, p.continuation.map(|c| format!("{ACCOUNT}{c}"))));
                        }
                    }
                }
                if chip == 0 && crate::recommend::available() {
                    // no account: videos related to what was watched and searched here,
                    // with new uploads from local subscriptions mixed in
                    let mut picks = crate::recommend::for_you();
                    if !picks.is_empty() {
                        if !store::subscriptions().is_empty() {
                            let (feed, _) = crate::feed::cached_feed(None);
                            let mut subs = feed.into_iter().take(30).map(Item::Video);
                            let mut out = Vec::new();
                            for (i, it) in picks.drain(..).enumerate() {
                                out.push(it);
                                if i % 3 == 2 {
                                    out.extend(subs.next());
                                }
                            }
                            picks = out;
                        }
                        return Ok((compact_home_items(freshen(picks), namespace_for_fetch.as_deref()), None));
                    }
                }
                if chip == RECENT {
                    return Ok((compact_home_items(recently_uploaded()?, namespace_for_fetch.as_deref()), None));
                }
                if chip == 0 {
                    if !crate::incognito::active() {
                        let subs = store::subscriptions();
                        if !subs.is_empty() {
                            let (mut feed, oldest) = crate::feed::cached_feed(None);
                            let stale = oldest.map(|o| crate::api::json::now() - o > 3600).unwrap_or(true);
                            if feed.is_empty() || stale {
                                feed = crate::feed::refresh(None, |_, _| {}).0;
                            }
                            // only the subscriptions: popular videos from unrelated channels mixed
                            // in here read as random videos in the feed
                            let items: Vec<Item> = feed.into_iter().take(80).map(Item::Video).collect();
                            // newest first, but one channel that uploads a lot doesn't fill the screen (#309)
                            return Ok((compact_home_items(freshen(crate::recommend::spread_by_channel(items)), namespace_for_fetch.as_deref()), None));
                        }
                    }
                    // no subscriptions: popular from several categories, interleaved
                    let lists: Vec<Vec<Item>> = std::thread::scope(|s| {
                        let hs: Vec<_> = EXPLORE
                            .iter()
                            .take(4)
                            .map(|(_, id)| s.spawn(move || innertube::explore(id).map(|p| p.items).unwrap_or_default()))
                            .collect();
                        hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
                    });
                    let mut out = Vec::new();
                    let mut iters: Vec<_> = lists.into_iter().map(|l| l.into_iter().filter(|i| matches!(i, Item::Video(_)))).collect();
                    let mut seen = std::collections::HashSet::new();
                    loop {
                        let mut any = false;
                        for it in iters.iter_mut() {
                            if let Some(x) = it.next() {
                                any = true;
                                if let Item::Video(v) = &x {
                                    if seen.insert(v.id.clone()) {
                                        out.push(x);
                                    }
                                }
                            }
                        }
                        if !any {
                            break;
                        }
                    }
                    Ok((compact_home_items(freshen(out), namespace_for_fetch.as_deref()), None))
                } else {
                    if chip == MUSIC_CHIP && crate::api::auth::signed_in() {
                        // the account's own music picks, each opening as a mix
                        if let Ok(p) = crate::api::auth::music() {
                            if !p.items.is_empty() {
                                return Ok((compact_home_items(p.items, namespace_for_fetch.as_deref()), p.continuation.map(|c| format!("{MUSIC}{c}"))));
                            }
                        }
                    }
                    let p = innertube::explore(EXPLORE[chip - 1].1)?;
                    Ok((compact_home_items(p.items, namespace_for_fetch.as_deref()), p.continuation))
                }
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                if this.serial != serial {
                    return;
                }
                crate::perf::mark("home feed fetched");
                match res {
                    Ok((items, cont)) => {
                        let items = home_cache::limit_items(items);
                        let cont = (items.len() < home_cache::MAX_HOME_ITEMS).then_some(cont).flatten();
                        if chip == 0 && !items.is_empty() {
                            if let Some(namespace) = namespace.as_deref() {
                                home_cache::save_home(&items, cont.as_deref(), namespace);
                            }
                        }
                        this.items = Load::Ready(Arc::new(items));
                        this.continuation = cont;
                    }
                    Err(e) => this.items = Load::Error(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn load_more(&mut self, cx: &mut Context<Self>) {
        if self.items.ready().is_some_and(|items| items.len() >= home_cache::MAX_HOME_ITEMS) {
            self.continuation = None;
            self.loading_more = false;
            return;
        }
        let Some(token) = self.continuation.clone() else {
            self.loading_more = false;
            return;
        };
        let serial = self.serial;
        let namespace = self.feed_namespace.clone();
        let namespace_for_fetch = namespace.clone();
        cx.spawn(async move |this, cx| {
            let res = blocking(move || {
                let page = if let Some(continuation) = token.strip_prefix(WEB) {
                    crate::api::web::browse_continue(continuation).map(|mut page| {
                        page.continuation = page.continuation.map(|next| format!("{WEB}{next}"));
                        page
                    })
                } else if let Some(continuation) = token.strip_prefix(MUSIC) {
                    crate::api::auth::music_continue(continuation).map(|mut page| {
                        page.continuation = page.continuation.map(|next| format!("{MUSIC}{next}"));
                        page
                    })
                } else {
                    match token.strip_prefix(ACCOUNT) {
                        Some(continuation) => crate::api::auth::browse_continue(continuation).map(|mut page| {
                            page.continuation = page.continuation.map(|next| format!("{ACCOUNT}{next}"));
                            page
                        }),
                        None => innertube::browse_continue(&token),
                    }
                };
                page.map(|page| {
                    let continuation = page.continuation;
                    (compact_home_items(page.items, namespace_for_fetch.as_deref()), continuation)
                })
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                if this.serial != serial || this.feed_namespace != namespace {
                    return;
                }
                this.loading_more = false;
                if let Ok((next_items, next_continuation)) = res {
                    let reached_limit = if let Some(items) = this.items.ready_mut() {
                        let items = Arc::make_mut(items);
                        items.extend(next_items);
                        if items.len() > home_cache::MAX_HOME_ITEMS {
                            items.truncate(home_cache::MAX_HOME_ITEMS);
                        }
                        items.len() >= home_cache::MAX_HOME_ITEMS
                    } else {
                        true
                    };
                    this.continuation = if reached_limit { None } else { next_continuation };
                    if this.chip == 0 {
                        if let (Some(items), Some(namespace)) = (this.items.ready(), namespace.as_deref()) {
                            home_cache::save_home(items, this.continuation.as_deref(), namespace);
                        }
                    }
                } else {
                    this.continuation = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn sync_rows(&mut self, rows: Vec<FeedRow>, card_width: Pixels, rem: Pixels, window: &Window, cx: &Context<Self>) -> bool {
        let geometry_changed = self.row_size != (card_width, rem);
        if !geometry_changed && self.rows.as_ref() == &rows {
            return false;
        }

        let old_count = self.scroll.item_count();
        let new_count = rows.len();
        let shared = old_count.min(new_count);
        if new_count != old_count {
            self.scroll.splice(shared..old_count, new_count - shared);
        }
        if geometry_changed {
            self.scroll.remeasure();
        } else if let Some(first_changed) = self.rows.iter().zip(&rows).position(|(old, new)| old != new) {
            self.scroll.remeasure_items(first_changed..shared);
        }
        self.rows = Arc::new(rows);
        self.row_size = (card_width, rem);

        // Width changes clear the list's estimates during layout. Seed any still
        // unmeasured rows after that layout so the scrollbar can reach the end.
        let state = self.scroll.clone();
        let entity = cx.entity_id();
        let estimate = card_width * (9. / 16.) + rem * 7.0 + grid_row_gap();
        window.on_next_frame(move |_, cx| {
            state.with_uniform_item_height(estimate);
            cx.notify(entity);
        });
        true
    }
}

impl Render for HomePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if crate::incognito::active() {
            self.resident_cache.lock().clear();
        }
        let current_namespace = home_cache::feed_namespace(self.chip);
        if self.feed_namespace != current_namespace {
            self.load(cx);
        }
        let p = pal(cx);
        let s = store::settings_snapshot();
        if self.feed_hidden != (self.chip == 0 && s.hide_home_feed) {
            self.load(cx);
        }
        let rem = window.rem_size();
        let width = content_width(cx);
        let (columns, card_width) = grid_columns(width, 300.0, rem);
        let mut chips: Vec<AnyElement> = vec![
            chip(
                "chip-all",
                if !crate::incognito::active() && (crate::api::auth::signed_in() || crate::api::web::connected() || !store::subscriptions().is_empty()) {
                    t("All")
                } else if crate::recommend::available() {
                    t("For you")
                } else {
                    t("Popular")
                },
                self.chip == 0,
                cx,
            )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.chip = 0;
                    this.load(cx);
                }))
                .into_any_element(),
        ];
        if !crate::incognito::active() {
            chips.push(
                chip("chip-recent", t("Recently uploaded"), self.chip == RECENT, cx)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.chip = RECENT;
                        this.load(cx);
                    }))
                    .into_any_element(),
            );
        }
        if !s.hide_explore {
            for (i, (name, _)) in EXPLORE.iter().enumerate() {
                chips.push(
                    chip(SharedString::from(format!("chip-{i}")), t(name), self.chip == i + 1, cx)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.chip = i + 1;
                            this.load(cx);
                        }))
                        .into_any_element(),
                );
            }
        }
        if self.chip == MUSIC_CHIP {
            let on = crate::ui::music::on(cx);
            chips.push(div().flex_1().into_any_element());
            chips.push(
                chip("chip-music-mode", t(if on { "Leave music mode" } else { "Music mode" }), on, cx)
                    .on_click(move |_, _, cx| crate::ui::music::set(!on, cx))
                    .into_any_element(),
            );
        }
        let message = |content: AnyElement| {
            div().absolute().inset_0().px_6().pt_2().pb_24().child(content).into_any_element()
        };
        let body: AnyElement = match &self.items {
            _ if self.feed_hidden => div().into_any_element(),
            Load::Loading => message(spinner(cx).into_any_element()),
            Load::Error(e) => message(error_state(e, cx).into_any_element()),
            Load::Ready(items) => {
                let items = items.clone();
                let mut rows = feed_rows(&items, &s, columns, width, rem, cx);
                if rows.is_empty() && self.continuation.is_none() {
                    message(empty_state("tv", "Nothing here yet", "", cx).into_any_element())
                } else {
                    if self.loading_more {
                        rows.push(FeedRow::Loading { gap: rem * 6.0 });
                    } else if self.continuation.is_none() && !rows.is_empty() {
                        rows.push(FeedRow::End);
                    } else if let Some(FeedRow::Cards { gap, .. } | FeedRow::Shorts { gap, .. }) = rows.last_mut() {
                        // Include the bottom margin in the last item's measured height
                        // so jumping to the end also reveals the last card's metadata.
                        *gap += rem * 6.0;
                    }
                    let changed = self.sync_rows(rows, card_width, rem, window, cx);
                    if !changed && !self.loading_more && self.continuation.is_some() && near_bottom(&self.scroll, 900.0) {
                        self.loading_more = true;
                        cx.defer_in_entity(|page, cx| page.load_more(cx));
                        cx.notify();
                    }
                    let rows = self.rows.clone();
                    let resident_cache = self.resident_cache.clone();
                    let namespace = self.feed_namespace.clone();
                    list(self.scroll.clone(), move |index, _, cx| {
                        render_feed_row(&rows[index], &items, card_width, namespace.as_deref(), &resident_cache, cx)
                    })
                        .absolute().inset_0().px_6().pt_2().into_any_element()
                }
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(chip_row("home-chips", &self.chip_scroll, chips, cx.entity_id(), cx).py_3().bg(p.bg))
            .child(scroll_viewport("home-scroll", &self.scroll, body, window, cx))
    }
}
