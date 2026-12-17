//! StopRU: hides Russian-language videos and, optionally, tells YouTube to stop
//! recommending them. Russian is recognised by the letters ы, ъ, э and ё, which
//! Ukrainian never uses (Bulgarian, Belarusian and a few other languages do, so
//! those can be caught by mistake).

use crate::api::json::{find, find_all};
use crate::api::types::VideoItem;
use crate::store::Settings;
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

const RU_ONLY: [char; 8] = ['ы', 'ъ', 'э', 'ё', 'Ы', 'Ъ', 'Э', 'Ё'];
/// Pause between two requests to YouTube.
const PAUSE: Duration = Duration::from_secs(4);
/// Most requests sent to YouTube per app run.
const RUN_LIMIT: usize = 40;
const QUEUE_LIMIT: usize = 200;

pub fn has_ru_letters(s: &str) -> bool {
    s.chars().any(|c| RU_ONLY.contains(&c))
}

pub fn is_russian(v: &VideoItem) -> bool {
    has_ru_letters(&v.title) || has_ru_letters(&v.channel_name)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    NotInterested,
    DontRecommend,
}

#[derive(Clone, Default)]
struct Tokens {
    not_interested: Option<String>,
    dont_recommend: Option<String>,
}

impl Tokens {
    fn get(&self, kind: Kind) -> Option<&String> {
        match kind {
            Kind::NotInterested => self.not_interested.as_ref(),
            Kind::DontRecommend => self.dont_recommend.as_ref(),
        }
    }
}

/// One video of the account's feed, with what YouTube offers to do with it.
#[derive(Clone)]
enum FeedbackSession {
    Tv(Arc<()>),
    Web(Arc<()>),
}

impl FeedbackSession {
    fn is_current(&self) -> bool {
        match self {
            Self::Tv(session) => crate::api::auth::is_current_session(session),
            Self::Web(session) => crate::api::web::is_current_session(session),
        }
    }

    fn send(&self, token: &str) -> Result<Value, String> {
        let body = json!({ "feedbackTokens": [token] });
        match self {
            Self::Tv(session) => crate::api::auth::tv_call_for_session("feedback", body, Some(session)),
            Self::Web(session) => crate::api::web::web_call_for_session(session, "feedback", body),
        }
        .map_err(|e| e.to_string())
    }
}

pub struct Candidate {
    id: String,
    channel_id: Option<String>,
    channel_name: String,
    russian: bool,
    tokens: Tokens,
    session: Option<FeedbackSession>,
    /// (icon, text, kind) of the feedback items in its menu, for the debug file
    menu: Vec<(String, String, Option<Kind>)>,
}

fn classify(icon: &str, text: &str) -> Option<Kind> {
    let icon = icon.to_ascii_uppercase();
    let text = text.to_lowercase();
    if text.contains("don't recommend")
        || text.contains("do not recommend")
        || text.contains("не рекомендувати")
        || text.contains("не рекомендовать")
        || (text.contains("recommend") && text.contains("channel"))
    {
        return Some(Kind::DontRecommend);
    }
    if text.contains("not interested") || text.contains("не цікав") || text.contains("не интерес") {
        return Some(Kind::NotInterested);
    }
    if icon.contains("NOT_INTERESTED") {
        return Some(Kind::NotInterested);
    }
    if icon.contains("REMOVE_CIRCLE") || icon.contains("DO_NOT_RECOMMEND") || icon.contains("BLOCK") {
        return Some(Kind::DontRecommend);
    }
    None
}

fn strings(v: &Value, out: &mut String) {
    match v {
        Value::String(s) => {
            out.push_str(s);
            out.push(' ');
        }
        Value::Array(a) => a.iter().for_each(|c| strings(c, out)),
        Value::Object(m) => {
            for (k, c) in m {
                if k != "feedbackToken" {
                    strings(c, out);
                }
            }
        }
        _ => {}
    }
}

/// (icon, text, feedback token) of every menu entry of a card that sends feedback.
fn menu_items(node: &Value) -> Vec<(String, String, String)> {
    let mut items = Vec::new();
    find_all(node, "menuServiceItemRenderer", &mut items);
    find_all(node, "listItemViewModel", &mut items);
    let mut out = Vec::new();
    for item in items {
        let Some(token) = find(item, "feedbackEndpoint")
            .and_then(|e| e.get("feedbackToken"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let icon = find(item, "iconType")
            .or_else(|| find(item, "imageName"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut text = String::new();
        strings(item, &mut text);
        out.push((icon, text.chars().take(80).collect(), token.to_string()));
    }
    out
}

impl Candidate {
    pub fn new(v: &VideoItem, node: &Value) -> Candidate {
        Self::with_session(v, node, crate::api::auth::session_identity().map(FeedbackSession::Tv))
    }

    pub fn new_tv(v: &VideoItem, node: &Value, session: Arc<()>) -> Candidate {
        Self::with_session(v, node, Some(FeedbackSession::Tv(session)))
    }

    pub fn new_web(v: &VideoItem, node: &Value, session: Arc<()>) -> Candidate {
        Self::with_session(v, node, Some(FeedbackSession::Web(session)))
    }

    fn with_session(v: &VideoItem, node: &Value, session: Option<FeedbackSession>) -> Candidate {
        let mut tokens = Tokens::default();
        let mut menu = Vec::new();
        for (icon, text, token) in menu_items(node) {
            let kind = classify(&icon, &text);
            match kind {
                Some(Kind::NotInterested) if tokens.not_interested.is_none() => tokens.not_interested = Some(token),
                Some(Kind::DontRecommend) if tokens.dont_recommend.is_none() => tokens.dont_recommend = Some(token),
                _ => {}
            }
            if menu.len() < 8 {
                menu.push((icon, text, kind));
            }
        }
        Candidate {
            id: v.id.clone(),
            channel_id: v.channel_id.clone(),
            channel_name: v.channel_name.clone(),
            russian: is_russian(v),
            tokens,
            session,
            menu,
        }
    }
}

fn token_map() -> &'static Mutex<HashMap<String, Tokens>> {
    static M: OnceLock<Mutex<HashMap<String, Tokens>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

fn queue() -> &'static Mutex<VecDeque<Candidate>> {
    static Q: OnceLock<Mutex<VecDeque<Candidate>>> = OnceLock::new();
    Q.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// IDs already waiting in the queue or currently being processed.
fn queued_ids() -> &'static Mutex<HashSet<String>> {
    static IDS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    IDS.get_or_init(|| Mutex::new(HashSet::new()))
}

static RUNNING: AtomicBool = AtomicBool::new(false);
static DUMPED: AtomicBool = AtomicBool::new(false);
static RUN_SENT: AtomicUsize = AtomicUsize::new(0);
static OK: AtomicUsize = AtomicUsize::new(0);
static FAILED: AtomicUsize = AtomicUsize::new(0);

/// (accepted by YouTube, not accepted) since the app started.
pub fn counts() -> (usize, usize) {
    (OK.load(Ordering::Relaxed), FAILED.load(Ordering::Relaxed))
}

/// The feedback token of a video from the account's feed, if YouTube gave one.
pub fn token_for(id: &str, kind: Kind) -> Option<String> {
    token_map().lock().get(id)?.get(kind).cloned()
}

/// Sends one feedback token to YouTube.
pub fn send(token: &str) -> Result<(), String> {
    let session = crate::api::auth::session_identity()
        .map(FeedbackSession::Tv)
        .ok_or_else(|| "not signed in".to_string())?;
    send_with_session(token, &session)
}

fn send_with_session(token: &str, session: &FeedbackSession) -> Result<(), String> {
    let res = session.send(token).and_then(|r| {
        if r.pointer("/feedbackResponses/0/isProcessed").and_then(Value::as_bool) == Some(false) {
            Err("YouTube did not process it".to_string())
        } else {
            Ok(())
        }
    });
    if res.is_ok() {
        OK.fetch_add(1, Ordering::Relaxed);
    } else {
        FAILED.fetch_add(1, Ordering::Relaxed);
    }
    res
}

fn write_debug(found: &[Candidate]) {
    let samples: Vec<Value> = found
        .iter()
        .filter(|c| !c.menu.is_empty())
        .take(3)
        .flat_map(|c| {
            c.menu
                .iter()
                .map(|m| json!({ "icon": m.0, "text": m.1, "kind": format!("{:?}", m.2) }))
        })
        .collect();
    let dump = json!({
        "videos": found.len(),
        "with_menu_feedback": found.iter().filter(|c| !c.menu.is_empty()).count(),
        "with_not_interested_token": found.iter().filter(|c| c.tokens.not_interested.is_some()).count(),
        "with_dont_recommend_token": found.iter().filter(|c| c.tokens.dont_recommend.is_some()).count(),
        "russian": found.iter().filter(|c| c.russian).count(),
        "samples": samples,
    });
    let _ = std::fs::write(
        crate::store::data_dir().join("stopru_debug.json"),
        serde_json::to_string_pretty(&dump).unwrap_or_default(),
    );
}

/// Called with every batch of the account's feed. Remembers the feedback tokens (so
/// the card menu can use them) and, when switched on, queues the Russian videos.
pub fn offer(found: Vec<Candidate>) {
    if found.is_empty() {
        return;
    }
    {
        let mut map = token_map().lock();
        if map.len() > 3000 {
            map.clear();
        }
        for c in &found {
            if c.tokens.not_interested.is_some() || c.tokens.dont_recommend.is_some() {
                map.insert(c.id.clone(), c.tokens.clone());
            }
        }
    }
    if !DUMPED.swap(true, Ordering::SeqCst) {
        write_debug(&found);
    }
    let s = crate::store::settings_snapshot();
    if !(s.stopru_not_interested || s.stopru_dont_recommend) {
        return;
    }
    let mut q = queue().lock();
    let mut ids = queued_ids().lock();
    for c in found.into_iter().filter(|c| c.russian && c.session.as_ref().is_some_and(FeedbackSession::is_current)) {
        if q.len() < QUEUE_LIMIT && ids.insert(c.id.clone()) {
            q.push_back(c);
        }
    }
    if !q.is_empty() && !RUNNING.swap(true, Ordering::SeqCst) {
        std::thread::spawn(worker);
    }
}

fn worker() {
    loop {
        let job = {
            let mut q = queue().lock();
            if RUN_SENT.load(Ordering::Relaxed) >= RUN_LIMIT {
                q.clear();
                queued_ids().lock().clear();
            }
            let job = q.pop_front();
            if job.is_none() {
                queued_ids().lock().clear();
                RUNNING.store(false, Ordering::SeqCst);
            }
            job
        };
        let Some(c) = job else { return };
        let s = crate::store::settings_snapshot();
        if !c.session.as_ref().is_some_and(FeedbackSession::is_current) {
            queued_ids().lock().remove(&c.id);
            continue;
        }
        let sent = handle(&c, &s);
        queued_ids().lock().remove(&c.id);
        RUN_SENT.fetch_add(sent, Ordering::Relaxed);
    }
}

fn done(key: &str) -> bool {
    crate::store::kv_get(key).is_some()
}

fn mark(key: &str) {
    crate::store::kv_set(key, "1");
}

/// Sends what the settings ask for about one Russian video; returns the number of
/// requests made.
fn handle(c: &Candidate, s: &Settings) -> usize {
    let mut sent = 0;
    let mut channel_blocked = false;
    if s.stopru_dont_recommend {
        if let (Some(cid), Some(token)) = (&c.channel_id, &c.tokens.dont_recommend) {
            let channel_key = format!("stopru_ch:{cid}");
            let seen_key = format!("stopru_seen:{}", c.id);
            if !done(&channel_key) && !crate::store::is_subscribed(cid) {
                // a channel is only blocked once it has two such videos, or when its own
                // name has Russian letters: one video can be a quote or a mistake
                let count_key = format!("stopru_cnt:{cid}");
                let mut count: usize = crate::store::kv_get(&count_key).and_then(|v| v.parse().ok()).unwrap_or(0);
                if !done(&seen_key) {
                    mark(&seen_key);
                    count += 1;
                    crate::store::kv_set(&count_key, &count.to_string());
                }
                if count >= 2 || has_ru_letters(&c.channel_name) {
                    if c.session.as_ref().is_some_and(|session| send_with_session(token, session).is_ok()) {
                        mark(&channel_key);
                        channel_blocked = true;
                    }
                    sent += 1;
                    std::thread::sleep(PAUSE);
                }
            }
        }
    }
    if s.stopru_not_interested && !channel_blocked {
        let key = format!("stopru_ni:{}", c.id);
        if let (false, Some(token)) = (done(&key), &c.tokens.not_interested) {
            if c.session.as_ref().is_some_and(|session| send_with_session(token, session).is_ok()) {
                mark(&key);
            }
            sent += 1;
            std::thread::sleep(PAUSE);
        }
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_the_russian_only_letters() {
        assert!(has_ru_letters("Съешь ещё"));
        assert!(has_ru_letters("ЭТО"));
        assert!(!has_ru_letters("Привіт, їжак є ґанок"));
        assert!(!has_ru_letters("Hello"));
    }

    #[test]
    fn classifies_menu_items_in_three_languages() {
        assert_eq!(classify("", "Not interested"), Some(Kind::NotInterested));
        assert_eq!(classify("", "Не цікавить"), Some(Kind::NotInterested));
        assert_eq!(classify("", "Не интересует"), Some(Kind::NotInterested));
        assert_eq!(classify("", "Don't recommend channel"), Some(Kind::DontRecommend));
        assert_eq!(classify("", "Не рекомендувати канал"), Some(Kind::DontRecommend));
        assert_eq!(classify("", "Не рекомендовать канал"), Some(Kind::DontRecommend));
        assert_eq!(classify("NOT_INTERESTED", "?"), Some(Kind::NotInterested));
        assert_eq!(classify("DELETE", "Remove from history"), None);
    }

    #[test]
    fn reads_tokens_from_a_card_menu() {
        let node = json!({"menu": {"items": [
            {"menuServiceItemRenderer": {"text": {"simpleText": "Save to Watch later"},
              "icon": {"iconType": "WATCH_LATER"}, "serviceEndpoint": {"feedbackEndpoint": {"feedbackToken": "w"}}}},
            {"menuServiceItemRenderer": {"text": {"simpleText": "Not interested"},
              "icon": {"iconType": "NOT_INTERESTED"}, "serviceEndpoint": {"feedbackEndpoint": {"feedbackToken": "ni"}}}},
            {"menuServiceItemRenderer": {"text": {"simpleText": "Don't recommend channel"},
              "icon": {"iconType": "REMOVE_CIRCLE"}, "serviceEndpoint": {"feedbackEndpoint": {"feedbackToken": "dr"}}}}
        ]}});
        let v = VideoItem { id: "x".into(), title: "Это тест".into(), ..Default::default() };
        let c = Candidate::new(&v, &node);
        assert!(c.russian);
        assert_eq!(c.tokens.not_interested.as_deref(), Some("ni"));
        assert_eq!(c.tokens.dont_recommend.as_deref(), Some("dr"));
    }
}
