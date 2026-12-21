use crate::api::innertube;
use crate::i18n::{t, tf};
use crate::api::types::*;
use crate::store;
use crate::ui::app::{MenuItem, open_menu};
use crate::ui::cards::*;
use crate::ui::widgets::*;
use crate::ui::*;
use gpui_kit::component::input::{Input, InputEvent, InputState};

#[path = "channel_cache.rs"]
mod channel_cache;

pub struct ChannelPage {
    id: String,
    data: Load<ChannelPage0>,
    tab: usize,
    tab_items: Load<Vec<Item>>,
    /// Latest / Popular / Oldest over the grid, like youtube.com
    sort_chips: Vec<crate::api::types::SortChip>,
    continuation: Option<String>,
    loading_more: bool,
    scroll: ScrollHandle,
    search: Entity<InputState>,
    searching: Option<String>,
    serial: u64,
    /// the channel description is shown in full
    about_open: bool,
    _sub: Subscription,
}

#[derive(Clone)]
struct ChannelPage0 {
    info: ChannelItem,
    banner: Option<String>,
    tabs: Vec<ChannelTab>,
}

/// Tabs shown, by kind (see ChannelTab::kind), so channels work in every content language.
const WANTED_TABS: &[&str] = &["featured", "videos", "shorts", "streams", "podcasts", "releases", "playlists", "courses", "shows"];

/// Keep a generous but finite result window per channel tab.
const MAX_CHANNEL_ITEMS: usize = 5_000;
const MAX_CHANNEL_DESCRIPTION_CHARS: usize = 400;

fn bounded_channel_text(value: Option<String>) -> Option<String> {
    value.map(|text| {
        let mut chars = text.chars();
        let mut result: String = chars.by_ref().take(MAX_CHANNEL_DESCRIPTION_CHARS).collect();
        if chars.next().is_some() {
            result.push('…');
        }
        result
    })
}

fn compact_channel_item(mut item: Item) -> Item {
    match &mut item {
        Item::Video(video) => {
            video.description_snippet = bounded_channel_text(video.description_snippet.take());
        }
        Item::Channel(channel) => {
            channel.description = bounded_channel_text(channel.description.take());
            // The channel page fetches complete About data separately.
            channel.description_links.clear();
            channel.external_links.clear();
            channel.view_count_text = None;
            channel.country_text = None;
            channel.joined_text = None;
        }
        Item::Playlist(_) => {}
    }
    item
}

fn append_channel_items(items: &mut Vec<Item>, incoming: Vec<Item>) {
    let key = |item: &Item| {
        let id = match item {
            Item::Video(video) => &video.id,
            Item::Channel(channel) => &channel.id,
            Item::Playlist(playlist) => &playlist.id,
        };
        (std::mem::discriminant(item), id.clone())
    };
    let mut seen: std::collections::HashSet<_> = items.iter().map(key).collect();
    for item in incoming {
        if items.len() >= MAX_CHANNEL_ITEMS {
            break;
        }
        let item = compact_channel_item(item);
        if seen.insert(key(&item)) {
            items.push(item);
        }
    }
}


impl ChannelPage {
    pub fn new(id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("Search channel")));
        let sub = cx.subscribe_in(&search, window, |this: &mut Self, st, ev: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                let q = st.read(cx).value().to_string();
                if !q.trim().is_empty() {
                    this.search_channel(q, cx);
                }
            }
        });
        let mut s = Self {
            id,
            data: Load::Loading,
            tab: 0,
            tab_items: Load::Loading,
            sort_chips: Vec::new(),
            continuation: None,
            loading_more: false,
            scroll: ScrollHandle::new(),
            search,
            searching: None,
            serial: 0,
            about_open: false,
            _sub: sub,
        };
        s.load(cx, false);
        s
    }

    fn load(&mut self, cx: &mut Context<Self>, force: bool) {
        let id = self.id.clone();
        let settings = store::settings_snapshot();
        let region = settings.region.clone();
        let language = settings.language.clone();
        let hide_shorts = settings.hide_shorts;
        if !force && let Some(cached) = channel_cache::load(&id, Some(crate::feed::VIDEOS_TAB), &region, &language, hide_shorts) {
            self.tab = cached.tabs.iter().position(|t| t.kind == "videos").unwrap_or(0);
            let mut items = Vec::new();
            append_channel_items(&mut items, cached.items);
            self.continuation = if items.len() < MAX_CHANNEL_ITEMS { cached.continuation } else { None };
            self.tab_items = Load::Ready(items);
            self.sort_chips = cached.sort_chips;
            crate::ui::app::remember_title(&cached.info.id, &cached.info.name);
            self.data = Load::Ready(ChannelPage0 { info: cached.info, banner: cached.banner, tabs: cached.tabs });
            cx.notify();
            return;
        }
        self.serial += 1;
        let serial = self.serial;
        cx.spawn(async move |this, cx| {
            // Videos tab first (most useful), header comes with it
            let res = blocking(move || innertube::channel_with_about(&id, Some(crate::feed::VIDEOS_TAB))).await;
            let _ = this.update(cx, |this, cx| {
                if this.serial != serial {
                    return;
                }
                match res {
                    Ok(mut cp) => {
                        let tabs: Vec<ChannelTab> = cp
                            .tabs
                            .into_iter()
                            .filter(|t| WANTED_TABS.contains(&t.kind.as_str()))
                            .filter(|t| !(store::settings_snapshot().hide_shorts && t.kind == "shorts"))
                            .collect();
                        this.tab = tabs.iter().position(|t| t.kind == "videos").unwrap_or(0);
                        let mut page_items = Vec::new();
                        append_channel_items(&mut page_items, std::mem::take(&mut cp.page.items));
                        this.continuation = if page_items.len() < MAX_CHANNEL_ITEMS { cp.page.continuation.clone() } else { None };
                        this.tab_items = Load::Ready(page_items.clone());
                        this.sort_chips = cp.sort_chips.clone();
                        let current = store::settings_snapshot();
                        if current.region == region && current.language == language && current.hide_shorts == hide_shorts {
                            channel_cache::save(
                                &cp.info, cp.banner.as_deref(), &tabs, Some(crate::feed::VIDEOS_TAB),
                                &page_items, this.continuation.as_deref(), &cp.sort_chips,
                                &region, &language, hide_shorts,
                            );
                        }
                        crate::ui::app::remember_title(&cp.info.id, &cp.info.name);
                        if !crate::incognito::active() && store::is_subscribed(&cp.info.id) {
                            store::subscribe(&cp.info.id, &cp.info.name, cp.info.avatar.as_deref());
                        }
                        this.data = Load::Ready(ChannelPage0 { info: cp.info, banner: cp.banner, tabs });
                    }
                    Err(e) => this.data = Load::Error(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn select_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(d) = self.data.ready() else { return };
        let Some(t) = d.tabs.get(idx).cloned() else { return };
        self.tab = idx;
        self.searching = None;
        self.serial += 1;
        let serial = self.serial;
        self.loading_more = false;
        let settings = store::settings_snapshot();
        if let Some(cached) = channel_cache::load(
            &self.id, t.params.as_deref(), &settings.region, &settings.language, settings.hide_shorts,
        ) {
            let mut items = Vec::new();
            append_channel_items(&mut items, cached.items);
            self.continuation = if items.len() < MAX_CHANNEL_ITEMS { cached.continuation } else { None };
            self.tab_items = Load::Ready(items);
            self.sort_chips = cached.sort_chips;
            // Keep the initial page header: its About-panel metadata was loaded
            // once during the first channel request and is richer than tab caches.
            cx.notify();
            return;
        }
        self.tab_items = Load::Loading;
        self.sort_chips.clear();
        self.continuation = None;
        let id = self.id.clone();
        let region = settings.region.clone();
        let language = settings.language.clone();
        let hide_shorts = settings.hide_shorts;
        cx.spawn(async move |this, cx| {
            let res = blocking(move || innertube::channel(&id, t.params.as_deref())).await;
            let _ = this.update(cx, |this, cx| {
                if this.serial != serial {
                    return;
                }
                match res {
                    Ok(mut cp) => {
                        let mut page_items = Vec::new();
                        append_channel_items(&mut page_items, std::mem::take(&mut cp.page.items));
                        this.continuation = if page_items.len() < MAX_CHANNEL_ITEMS { cp.page.continuation.clone() } else { None };
                        this.tab_items = Load::Ready(page_items.clone());
                        this.sort_chips = cp.sort_chips.clone();
                        let current = store::settings_snapshot();
                        if current.region == region && current.language == language && current.hide_shorts == hide_shorts {
                            if let Some(data) = this.data.ready() {
                                channel_cache::save(
                                    &data.info, data.banner.as_deref(), &data.tabs,
                                    data.tabs.get(this.tab).and_then(|tab| tab.params.as_deref()),
                                    &page_items, this.continuation.as_deref(), &cp.sort_chips,
                                    &region, &language, hide_shorts,
                                );
                            }
                        }
                    }
                    Err(e) => this.tab_items = Load::Error(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Reloads the tab sorted by the chip at `idx`.
    fn select_sort(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(token) = self.sort_chips.get(idx).filter(|c| !c.selected).map(|c| c.token.clone()) else { return };
        for (i, c) in self.sort_chips.iter_mut().enumerate() {
            c.selected = i == idx;
        }
        self.tab_items = Load::Loading;
        self.continuation = None;
        self.serial += 1;
        let serial = self.serial;
        let info = self.data.ready().map(|d| d.info.clone());
        cx.spawn(async move |this, cx| {
            let res = blocking(move || innertube::browse_continue(&token)).await;
            let _ = this.update(cx, |this, cx| {
                if this.serial != serial {
                    return;
                }
                match res {
                    Ok(mut p) => {
                        if let Some(info) = &info {
                            for it in p.items.iter_mut() {
                                if let Item::Video(v) = it {
                                    if v.channel_name.is_empty() {
                                        v.channel_name = info.name.clone();
                                    }
                                    v.channel_id.get_or_insert(info.id.clone());
                                    if v.channel_avatar.is_none() {
                                        v.channel_avatar = info.avatar.clone();
                                    }
                                }
                            }
                        }
                        this.tab_items = Load::Ready(p.items);
                        this.continuation = p.continuation;
                    }
                    Err(e) => this.tab_items = Load::Error(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn search_channel(&mut self, q: String, cx: &mut Context<Self>) {
        self.searching = Some(q.clone());
        self.tab_items = Load::Loading;
        self.continuation = None;
        self.loading_more = false;
        self.serial += 1;
        let serial = self.serial;
        let id = self.id.clone();
        cx.spawn(async move |this, cx| {
            let res = blocking(move || innertube::channel_search(&id, &q)).await;
            let _ = this.update(cx, |this, cx| {
                if this.serial != serial {
                    return;
                }
                match res {
                    Ok(p) => {
                        let mut items = Vec::new();
                        append_channel_items(&mut items, p.items);
                        this.continuation = if items.len() < MAX_CHANNEL_ITEMS { p.continuation } else { None };
                        this.tab_items = Load::Ready(items);
                    }
                    Err(e) => this.tab_items = Load::Error(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn load_more(&mut self, cx: &mut Context<Self>) {
        let Some(tok) = self.continuation.clone() else {
            self.loading_more = false;
            return;
        };
        // Keep a copy for the repeated-token guard; the request closure owns tok.
        let requested_token = tok.clone();
        let serial = self.serial;
        let info = self.data.ready().map(|d| d.info.clone());
        cx.spawn(async move |this, cx| {
            let res = blocking(move || innertube::browse_continue(&tok)).await;
            let _ = this.update(cx, |this, cx| {
                // A continuation belongs to the tab/search that requested it.
                if this.serial != serial {
                    return;
                }
                this.loading_more = false;
                match res {
                    Ok(mut p) => {
                        if let Some(info) = &info {
                            for it in p.items.iter_mut() {
                                if let Item::Video(v) = it {
                                    if v.channel_name.is_empty() {
                                        v.channel_name = info.name.clone();
                                    }
                                    v.channel_id.get_or_insert(info.id.clone());
                                }
                            }
                        }
                        let mut count = 0;
                        if let Some(items) = this.tab_items.ready_mut() {
                            append_channel_items(items, p.items);
                            count = items.len();
                        }
                        this.continuation = if count < MAX_CHANNEL_ITEMS
                            && p.continuation.as_deref() != Some(requested_token.as_str())
                        { p.continuation } else { None };
                    }
                    Err(_) => this.continuation = None,
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for ChannelPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        localize_placeholder(&self.search, "Search channel", window, cx);
        let p = pal(cx);
        let has_more = self.continuation.is_some();
        maybe_load_more(&self.scroll, &mut self.loading_more, has_more, cx, |this, cx| this.load_more(cx));
        let width = content_width(cx).min(px(1284.));
        let d = match &self.data {
            Load::Loading => return page_scroll("ch-scroll", &self.scroll).child(spinner(cx)).into_any_element(),
            Load::Error(e) => return page_scroll("ch-scroll", &self.scroll).child(error_state(e, cx)).into_any_element(),
            Load::Ready(d) => d.clone(),
        };
        let s = store::settings_snapshot();
        let subscribed = store::is_subscribed(&d.info.id);
        let speed = store::channel_speed(&d.info.id);
        let channel_views = d.info.view_count_text.clone().filter(|_| !s.hide_view_counts);
        let info2 = d.info.clone();
        let header = div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(d.banner.clone(), |el, b| {
                el.child(div().w_full().h(width / 6.2).rounded_2xl().overflow_hidden().bg(p.surface).child(img(SharedString::from(b)).size_full().rounded_2xl().object_fit(ObjectFit::Cover)))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_6()
                    .py_2()
                    .child(avatar(d.info.avatar.as_deref(), px(160.), &d.info.name, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .flex_1()
                            .child(selectable_text(SharedString::from(format!("ch-name-{}", d.info.id)), d.info.name.clone()).text_3xl().font_weight(FontWeight::BOLD).text_color(p.text))
                            .child(
                                selectable_text(
                                    SharedString::from(format!("ch-meta-{}", d.info.id)),
                                    [d.info.handle.clone(), d.info.subscribers_text.clone().filter(|_| !s.hide_subscriber_counts), d.info.video_count_text.clone()]
                                        .into_iter()
                                        .flatten()
                                        .collect::<Vec<_>>()
                                        .join(" • "),
                                )
                                .text_sm()
                                .text_color(p.text2),
                            )
                            .when(
                                d.info.description.as_deref().is_some_and(|desc| !desc.trim().is_empty())
                                    || channel_views.is_some()
                                    || d.info.country_text.is_some()
                                    || d.info.joined_text.is_some()
                                    || !d.info.external_links.is_empty(),
                                |el| {
                                    let desc = d.info.description.clone().unwrap_or_default();
                                    let short = clamp_text(desc.trim(), 2, 180);
                                    let truncated = short.is_some();
                                    let has_details = channel_views.is_some()
                                        || d.info.country_text.is_some()
                                        || d.info.joined_text.is_some()
                                        || !d.info.external_links.is_empty();
                                    let can_expand = truncated || has_details;
                                    let open = self.about_open;
                                    let mut about = div().flex().flex_col().gap_1().max_w(px(700.));
                                    if !desc.trim().is_empty() {
                                        let text = if open || !truncated {
                                            rich_text_with_links("ch-about", desc.trim().to_string(), &d.info.description_links)
                                        } else {
                                            selectable_text(
                                                SharedString::from(format!("ch-about-short-{}", d.info.id)),
                                                short.unwrap_or_default(),
                                            ).into_any_element()
                                        };
                                        about = about.child(div().text_sm().text_color(p.text2).child(text));
                                    }
                                    if open && has_details {
                                        let facts = [
                                            (t("Channel views"), channel_views.clone()),
                                            (t("Country"), d.info.country_text.clone()),
                                            (t("Joined"), d.info.joined_text.clone()),
                                        ];
                                        let mut details = div().flex().flex_col().gap_1();
                                        for (index, (label, value)) in facts.into_iter().enumerate() {
                                            if let Some(value) = value {
                                                details = details.child(
                                                    selectable_text(
                                                        SharedString::from(format!("ch-fact-{}-{index}", d.info.id)),
                                                        format!("{label}: {value}"),
                                                    )
                                                    .text_sm()
                                                    .text_color(p.text2),
                                                );
                                            }
                                        }
                                        if !d.info.external_links.is_empty() {
                                            details = details.child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap_3()
                                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(t("Links")))
                                                    .children(d.info.external_links.iter().enumerate().map(|(index, link)| {
                                                        let title = link.title.clone();
                                                        let display = if link.display.is_empty() { link.url.clone() } else { link.display.clone() };
                                                        let span = DescriptionLink { range: 0..display.len(), url: link.url.clone() };
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_0p5()
                                                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.text).child(title))
                                                            .child(div().text_xs().text_color(p.text2).child(rich_text_with_links(
                                                                SharedString::from(format!("ch-external-link-{}-{index}", d.info.id)),
                                                                display,
                                                                &[span],
                                                            )))
                                                    })),
                                            );
                                        }
                                        about = about.child(details);
                                    }
                                    about = about.when(can_expand, |element| {
                                        element.child(
                                            div()
                                                .id("ch-about-more")
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text)
                                                .cursor_pointer()
                                                .child(if open { t("Show less") } else { t("Show more") })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.about_open ^= true;
                                                    cx.notify();
                                                })),
                                        )
                                    });
                                    el.child(about)
                                },
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .pt_2()
                                    .child(subscribe_button("ch-sub".into(), &d.info, subscribed, cx))
                                    .child(pill("ch-refresh", Some("refresh-cw"), t("Refresh"), cx).on_click(cx.listener(|this, _, _, cx| {
                                        this.tab_items = Load::Loading;
                                        this.data = Load::Loading;
                                        this.continuation = None;
                                        this.sort_chips.clear();
                                        this.searching = None;
                                        this.serial += 1;
                                        this.load(cx, true);
                                    })))
                                    .when_some(speed, |el, sp| el.child(pill("ch-speed", Some("gauge"), tf!("{0}x speed", sp), cx)))
                                    .child(pill("ch-more", Some("ellipsis"), "", cx).w_9().px_0().justify_center().on_click(move |ev, window, cx| {
                                        // the channel's menu, as on its cards, plus what only its page knows
                                        let mut items = channel_menu_items(&info2);
                                        if store::speed_reset_available(&info2.id) {
                                            let id = info2.id.clone();
                                            items.push(MenuItem::new("gauge", t("Reset remembered speed"), move |_, cx| {
                                                store::clear_channel_speed(&id);
                                                cx.refresh_windows();
                                            }));
                                        }
                                        open_menu(ev.position(), items, window, cx);
                                    })),
                            ),
                    ),
            );
        let mut tabs = div().flex().items_center().gap_6().border_b_1().border_color(p.border);
        for (i, t) in d.tabs.iter().enumerate() {
            let active = i == self.tab && self.searching.is_none();
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("ct-{i}")))
                    .py_3()
                    .text_base()
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .text_color(if active { p.text } else { p.text2 })
                    .when(active, |el| el.border_b_2().border_color(p.text))
                    .hover(move |s| s.text_color(p.text))
                    .child(crate::i18n::t(&t.title).to_string())
                    .on_click(cx.listener(move |this, _, _, cx| this.select_tab(i, cx))),
            );
        }
        tabs = tabs.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .w(px(220.))
                .child(icon("search").size_4().text_color(p.text2))
                .child(Input::new(&self.search).appearance(false).cleanable(true)),
        );
        let tab_kind = d.tabs.get(self.tab).map(|t| t.kind.clone()).unwrap_or_default();
        let body: AnyElement = match &self.tab_items {
            Load::Loading => spinner(cx).into_any_element(),
            Load::Error(e) => error_state(e, cx).into_any_element(),
            Load::Ready(items) => {
                let items: Vec<&Item> = items
                    .iter()
                    .filter(|i| match i {
                        Item::Video(v) => !store::is_filtered(v, &s) || store::settings_snapshot().blocked_channels.iter().any(|(c, _)| Some(c) == v.channel_id.as_ref()),
                        // another blocked channel's card goes, like its videos (#267)
                        Item::Channel(c) => !store::is_blocked_channel(&c.id, &s),
                        _ => true,
                    })
                    .collect();
                let at_limit = items.len() >= MAX_CHANNEL_ITEMS;
                if items.is_empty() {
                    empty_state("video-off", "This channel has no content here", "", cx).into_any_element()
                } else if tab_kind == "shorts" && self.searching.is_none() {
                    let (_, w) = grid_columns(width, 200.0, window.rem_size());
                    let mut col = div().flex().flex_col().gap_6().child(grid(items.iter().filter_map(|i| i.as_video()).map(|v| shorts_card(v, w, cx)).collect(), width));
                    if at_limit { col = col.child(div().pt_3().text_sm().text_color(p.text2).child(t("Search results limit reached"))); }
                    if !has_more && !self.loading_more { col = col.child(end_of_feed_note(cx)); }
                    col.into_any_element()
                } else {
                    let (_, w) = grid_columns(width, 280.0, window.rem_size());
                    let mut col = div().flex().flex_col().gap_6().child(grid(items.iter().map(|i| grid_item(i, w, tab_kind == "featured" || self.searching.is_some(), cx)).collect(), width));
                    if self.loading_more {
                        col = col.child(spinner(cx));
                    }
                    if at_limit { col = col.child(div().text_sm().text_color(p.text2).child(t("Search results limit reached"))); }
                    if !has_more && !self.loading_more { col = col.child(end_of_feed_note(cx)); }
                    col.into_any_element()
                }
            }
        };
        page_scroll("ch-scroll", &self.scroll)
            .child(
                div()
                    .flex()
                    .justify_center()
                    .px_6()
                    .pt_4()
                    .pb_24()
                    .child(div().w(width).flex().flex_col().gap_4().child(header).child(tabs).when(self.searching.is_none() && !self.sort_chips.is_empty(), |d| {
                        d.child(div().flex().gap_3().children(self.sort_chips.iter().enumerate().map(|(i, c)| {
                            chip(SharedString::from(format!("ch-sort-{i}")), c.title.clone(), c.selected, cx)
                                .on_click(cx.listener(move |this, _, _, cx| this.select_sort(i, cx)))
                        })))
                    }).child(body)),
            )
            .into_any_element()
    }
}


#[cfg(test)]
mod channel_memory_tests {
    use super::{append_channel_items, bounded_channel_text, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_ITEMS};
    use crate::api::types::{Item, VideoItem};

    #[test]
    fn channel_results_are_deduplicated_and_bounded() {
        let mut items = Vec::new();
        append_channel_items(
            &mut items,
            (0..MAX_CHANNEL_ITEMS + 10)
                .map(|index| Item::Video(VideoItem { id: format!("video-{index}"), ..Default::default() }))
                .collect(),
        );
        assert_eq!(items.len(), MAX_CHANNEL_ITEMS);
        append_channel_items(
            &mut items,
            vec![Item::Video(VideoItem { id: "video-0".into(), ..Default::default() })],
        );
        assert_eq!(items.len(), MAX_CHANNEL_ITEMS);
    }

    #[test]
    fn channel_description_text_is_capped_without_splitting_unicode() {
        let compact = bounded_channel_text(Some("я".repeat(MAX_CHANNEL_DESCRIPTION_CHARS + 5))).unwrap();
        assert_eq!(compact.chars().count(), MAX_CHANNEL_DESCRIPTION_CHARS + 1);
        assert!(compact.ends_with('…'));
        assert_eq!(bounded_channel_text(None), None);
    }
}
