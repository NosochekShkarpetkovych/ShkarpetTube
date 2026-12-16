//! The "Like + comment" button: the user's comment groups, and the rules that keep
//! the button from being used for spam.
//!
//! Rules (kept in code, not settings):
//!  * a video gets at most ONE comment from this app (the video ids are remembered);
//!  * the button only ever likes, it never removes a like;
//!  * the comment goes out right after the click, but never sooner than
//!    `MIN_GAP` after the previous one;
//!  * there is no batch mode: one click, one video.
//!
//! The data is one JSON value in the settings key-value store:
//! `{"groups":[{"id","letter","title","enabled","comments":[{"id","text"}]}],"commented_videos":[..]}`.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const KEY: &str = "quick_comments";
/// How many commented video ids are kept (the oldest are forgotten first).
const MAX_REMEMBERED: usize = 5000;
/// YouTube's own limit for one comment.
const MAX_TEXT: usize = 10_000;
/// Group letters are offered in this order.
const LETTERS: &str = "АБВГДЕЖЗИКЛМНОПРСТУФХЦЧШЩЮЯ";

/// The pause between two comments sent with the button.
pub const MIN_GAP: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Comment {
    pub id: String,
    pub text: String,
    /// Disabled comments stay visible in the editor but are excluded from picks.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool { true }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: String,
    pub letter: String,
    pub title: String,
    pub description: String,
    pub enabled: bool,
    pub comments: Vec<Comment>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub groups: Vec<Group>,
    pub commented_videos: Vec<String>,
    /// false: the comment is sent right away (after the short pause);
    /// true: it is put into the comment box first, so it can be changed.
    pub confirm_first: bool,
}

/// Why a change was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// at least one group has to stay active
    LastActive,
    /// at least one group has to stay
    LastGroup,
    NotFound,
}

impl Data {
    /// Restores what has to be true: there is a group, and one of the groups is active.
    pub fn normalize(&mut self) {
        if self.groups.is_empty() {
            let id = self.fresh_id();
            self.groups.push(Group { id, letter: LETTERS.chars().next().unwrap_or('А').to_string(), title: String::new(), description: String::new(), enabled: true, comments: Vec::new() });
        }
        if !self.groups.iter().any(|g| g.enabled) {
            self.groups[0].enabled = true;
        }
        let over = self.commented_videos.len().saturating_sub(MAX_REMEMBERED);
        if over > 0 {
            self.commented_videos.drain(..over);
        }
    }

    /// An id no group or comment has.
    fn fresh_id(&self) -> String {
        let used = self.groups.iter().flat_map(|g| std::iter::once(&g.id).chain(g.comments.iter().map(|c| &c.id)));
        let max = used.filter_map(|id| id.parse::<u64>().ok()).max().unwrap_or(0);
        (max + 1).to_string()
    }

    fn next_letter(&self) -> String {
        let taken: Vec<String> = self.groups.iter().map(|g| g.letter.to_uppercase()).collect();
        LETTERS.chars().map(|c| c.to_string()).find(|l| !taken.contains(l)).unwrap_or_else(|| (self.groups.len() + 1).to_string())
    }

    fn enabled_count(&self) -> usize {
        self.groups.iter().filter(|g| g.enabled).count()
    }

    fn group_mut(&mut self, id: &str) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    pub fn add_group(&mut self) -> String {
        let id = self.fresh_id();
        let letter = self.next_letter();
        self.groups.push(Group { id: id.clone(), letter, title: String::new(), description: String::new(), enabled: true, comments: Vec::new() });
        id
    }

    pub fn delete_group(&mut self, id: &str) -> Result<(), Refusal> {
        let Some(group) = self.groups.iter().find(|g| g.id == id) else { return Err(Refusal::NotFound) };
        if self.groups.len() <= 1 {
            return Err(Refusal::LastGroup);
        }
        if group.enabled && self.enabled_count() <= 1 {
            return Err(Refusal::LastActive);
        }
        self.groups.retain(|g| g.id != id);
        Ok(())
    }

    pub fn set_enabled(&mut self, id: &str, on: bool) -> Result<(), Refusal> {
        let Some(group) = self.groups.iter().find(|g| g.id == id) else { return Err(Refusal::NotFound) };
        if !on && group.enabled && self.enabled_count() <= 1 {
            return Err(Refusal::LastActive);
        }
        if let Some(g) = self.group_mut(id) {
            g.enabled = on;
        }
        Ok(())
    }

    /// An empty letter is ignored (a group always has one); at most 3 characters.
    pub fn set_letter(&mut self, id: &str, letter: &str) {
        let letter: String = letter.trim().chars().take(3).collect::<String>().to_uppercase();
        if letter.is_empty() {
            return;
        }
        if let Some(g) = self.group_mut(id) {
            g.letter = letter;
        }
    }

    pub fn set_title(&mut self, id: &str, title: &str) {
        let title: String = title.trim().chars().take(60).collect();
        if let Some(g) = self.group_mut(id) {
            g.title = title;
        }
    }

    pub fn set_description(&mut self, id: &str, description: &str) {
        let description: String = description.trim().chars().take(240).collect();
        if let Some(g) = self.group_mut(id) {
            g.description = description;
        }
    }

    pub fn set_comment_enabled(&mut self, group: &str, comment: &str, enabled: bool) -> bool {
        match self.group_mut(group).and_then(|g| g.comments.iter_mut().find(|c| c.id == comment)) {
            Some(c) => { c.enabled = enabled; true }
            None => false,
        }
    }

    /// Adds a comment to a group; false when the text is empty.
    pub fn add_comment(&mut self, group: &str, text: &str) -> bool {
        let text = clean(text);
        if text.is_empty() {
            return false;
        }
        let id = self.fresh_id();
        match self.group_mut(group) {
            Some(g) => {
                g.comments.push(Comment { id, text, enabled: true });
                true
            }
            None => false,
        }
    }

    /// Changes a comment; false (and nothing changes) when the new text is empty.
    pub fn edit_comment(&mut self, group: &str, comment: &str, text: &str) -> bool {
        let text = clean(text);
        if text.is_empty() {
            return false;
        }
        match self.group_mut(group).and_then(|g| g.comments.iter_mut().find(|c| c.id == comment)) {
            Some(c) => {
                c.text = text;
                true
            }
            None => false,
        }
    }

    pub fn delete_comment(&mut self, group: &str, comment: &str) {
        if let Some(g) = self.group_mut(group) {
            g.comments.retain(|c| c.id != comment);
        }
    }

    /// Every comment of every active group.
    pub fn pool(&self) -> Vec<&str> {
        self.groups.iter().filter(|g| g.enabled).flat_map(|g| g.comments.iter()).filter(|c| c.enabled).map(|c| c.text.as_str()).filter(|t| !t.trim().is_empty()).collect()
    }

    /// A comment from the pool of all active groups. `r` is any random number;
    /// None when there is nothing to send.
    pub fn pick(&self, r: usize) -> Option<String> {
        let pool = self.pool();
        if pool.is_empty() { None } else { Some(pool[r % pool.len()].to_string()) }
    }

    /// A comment from one particular group (active or not), for the "send from this
    /// group" button. None when the group is missing or has no comments.
    pub fn pick_from(&self, group: &str, r: usize) -> Option<String> {
        let group = self.groups.iter().find(|g| g.id == group && g.enabled)?;
        let list: Vec<&str> = group.comments.iter().filter(|c| c.enabled).map(|c| c.text.as_str()).filter(|t| !t.trim().is_empty()).collect();
        if list.is_empty() { None } else { Some(list[r % list.len()].to_string()) }
    }

    pub fn already_commented(&self, video: &str) -> bool {
        self.commented_videos.iter().any(|v| v == video)
    }

    pub fn mark_commented(&mut self, video: &str) {
        if !self.already_commented(video) {
            self.commented_videos.push(video.to_string());
        }
    }

    pub fn unmark_commented(&mut self, video: &str) {
        self.commented_videos.retain(|v| v != video);
    }

    /// "А · funny comments" (just the letter when the group has no name).
    pub fn label(group: &Group) -> String {
        if group.title.is_empty() { group.letter.clone() } else { format!("{} · {}", group.letter, group.title) }
    }
}

fn clean(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT).collect()
}

// ───────────────────────── stored data ─────────────────────────

static CACHE: Mutex<Option<Data>> = Mutex::new(None);

fn read_stored() -> Data {
    let mut data: Data = crate::store::kv_get(KEY).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    data.normalize();
    data
}

/// The current data (a copy).
pub fn load() -> Data {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache.get_or_insert_with(read_stored).clone()
}

/// Changes the data and saves it.
pub fn update<R>(f: impl FnOnce(&mut Data) -> R) -> R {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let data = cache.get_or_insert_with(read_stored);
    let result = f(data);
    data.normalize();
    if let Ok(json) = serde_json::to_string(&*data) {
        crate::store::kv_set(KEY, &json);
    }
    result
}

// ───────────────────────── pause between comments ─────────────────────────

static LAST_SENT: Mutex<Option<Instant>> = Mutex::new(None);
static IN_FLIGHT: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// another comment is being sent right now
    Busy,
    /// the previous comment was sent too recently (seconds left)
    Cooldown(u64),
}

/// Asks for permission to send one comment. Ok(()) reserves the slot: call
/// `finish` when the comment was sent or the attempt failed.
pub fn begin() -> Result<(), Wait> {
    let left = {
        let last = LAST_SENT.lock().unwrap_or_else(|e| e.into_inner());
        last.and_then(|t| MIN_GAP.checked_sub(t.elapsed())).filter(|d| !d.is_zero())
    };
    if let Some(left) = left {
        return Err(Wait::Cooldown(left.as_secs() + 1));
    }
    if IN_FLIGHT.swap(true, Ordering::SeqCst) {
        return Err(Wait::Busy);
    }
    Ok(())
}

/// Ends the slot taken by `begin`; a sent comment starts the pause.
pub fn finish(sent: bool) {
    if sent {
        *LAST_SENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }
    IN_FLIGHT.store(false, Ordering::SeqCst);
}

// ───────────────────────── "open the Comments settings" ─────────────────────────

static OPEN_SETTINGS: AtomicBool = AtomicBool::new(false);

/// Asks the Settings page (opened next) to show the Comments section.
pub fn request_settings() {
    OPEN_SETTINGS.store(true, Ordering::SeqCst);
}

/// True once after `request_settings`.
pub fn take_settings_request() -> bool {
    OPEN_SETTINGS.swap(false, Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        let mut d = Data::default();
        d.normalize();
        d
    }

    #[test]
    fn there_is_always_an_active_group() {
        let mut d = Data::default();
        d.normalize();
        assert_eq!(d.groups.len(), 1);
        assert!(d.groups[0].enabled);
        // all groups off in a saved file: the first one is turned on again
        let mut d: Data = serde_json::from_str(r#"{"groups":[{"id":"1","letter":"А","enabled":false},{"id":"2","letter":"Б","enabled":false}]}"#).unwrap();
        d.normalize();
        assert_eq!(d.enabled_count(), 1);
        assert!(d.groups[0].enabled);
    }

    #[test]
    fn the_last_active_group_cannot_be_turned_off_or_deleted() {
        let mut d = data();
        let a = d.groups[0].id.clone();
        assert_eq!(d.set_enabled(&a, false), Err(Refusal::LastActive));
        assert_eq!(d.delete_group(&a), Err(Refusal::LastGroup));
        let b = d.add_group();
        assert_eq!(d.groups[1].letter, "Б");
        // A and B are active: one of them can go off, then the other cannot
        assert_eq!(d.set_enabled(&a, false), Ok(()));
        assert_eq!(d.set_enabled(&b, false), Err(Refusal::LastActive));
        // the only active group cannot be deleted while another one is off
        assert_eq!(d.delete_group(&b), Err(Refusal::LastActive));
        // the inactive one can
        assert_eq!(d.delete_group(&a), Ok(()));
        assert_eq!(d.groups.len(), 1);
        assert_eq!(d.delete_group("nope"), Err(Refusal::NotFound));
    }

    #[test]
    fn old_comments_default_to_enabled_and_new_comments_can_be_disabled() {
        let d: Data = serde_json::from_str(r#"{"groups":[{"id":"1","letter":"А","comments":[{"id":"2","text":"legacy"}]}]}"#).unwrap();
        assert!(d.groups[0].comments[0].enabled);
        assert_eq!(d.groups[0].description, "");
        let mut d = data();
        let group = d.groups[0].id.clone();
        assert!(d.add_comment(&group, "one"));
        let comment = d.groups[0].comments[0].id.clone();
        assert!(d.pool().contains(&"one"));
        assert!(d.set_comment_enabled(&group, &comment, false));
        assert!(d.pool().is_empty());
        assert_eq!(d.pick_from(&group, 0), None);
        assert!(d.set_comment_enabled(&group, &comment, true));
        assert_eq!(d.pick_from(&group, 0), Some("one".to_string()));
    }

    #[test]
    fn group_descriptions_are_saved_and_trimmed() {
        let mut d = data();
        let group = d.groups[0].id.clone();
        d.set_description(&group, "  For friendly videos  ");
        assert_eq!(d.groups[0].description, "For friendly videos");
    }

    #[test]
    fn comments_are_added_edited_and_deleted() {
        let mut d = data();
        let g = d.groups[0].id.clone();
        assert!(!d.add_comment(&g, "   "));
        assert!(d.add_comment(&g, "  nice one  "));
        assert!(d.add_comment(&g, "second"));
        let first = d.groups[0].comments[0].clone();
        assert_eq!(first.text, "nice one");
        assert_ne!(first.id, d.groups[0].comments[1].id);
        assert!(!d.edit_comment(&g, &first.id, ""));
        assert_eq!(d.groups[0].comments[0].text, "nice one");
        assert!(d.edit_comment(&g, &first.id, "better"));
        assert_eq!(d.groups[0].comments[0].text, "better");
        d.delete_comment(&g, &first.id);
        assert_eq!(d.groups[0].comments.len(), 1);
    }

    #[test]
    fn the_text_comes_from_all_active_groups_only() {
        let mut d = data();
        let a = d.groups[0].id.clone();
        let b = d.add_group();
        let c = d.add_group();
        d.add_comment(&a, "from A");
        d.add_comment(&b, "from B");
        d.add_comment(&c, "from C");
        d.set_enabled(&c, false).unwrap();
        let mut pool = d.pool();
        pool.sort();
        assert_eq!(pool, vec!["from A", "from B"]);
        let picked: Vec<String> = (0..10).filter_map(|r| d.pick(r)).collect();
        assert!(picked.iter().all(|t| t == "from A" || t == "from B"));
        assert!(picked.contains(&"from A".to_string()) && picked.contains(&"from B".to_string()));
    }

    #[test]
    fn nothing_to_send_when_the_active_groups_are_empty() {
        let mut d = data();
        let a = d.groups[0].id.clone();
        let b = d.add_group();
        d.add_comment(&b, "only in an inactive group");
        d.set_enabled(&b, false).unwrap();
        assert_eq!(d.pick(7), None);
        d.add_comment(&a, "x");
        assert_eq!(d.pick(7), Some("x".to_string()));
    }

    #[test]
    fn a_comment_can_be_taken_from_one_group_even_when_it_is_off() {
        let mut d = data();
        let a = d.groups[0].id.clone();
        let b = d.add_group();
        d.add_comment(&a, "from A");
        d.add_comment(&b, "from B");
        d.set_enabled(&b, false).unwrap();
        assert_eq!(d.pick_from(&b, 3), None);
        assert_eq!(d.pick_from(&a, 0), Some("from A".to_string()));
        assert_eq!(d.pick_from("nope", 0), None);
        let c = d.add_group();
        assert_eq!(d.pick_from(&c, 0), None);
    }

    #[test]
    fn one_comment_per_video() {
        let mut d = data();
        assert!(!d.already_commented("abc"));
        d.mark_commented("abc");
        d.mark_commented("abc");
        assert!(d.already_commented("abc"));
        assert_eq!(d.commented_videos.len(), 1);
        d.unmark_commented("abc");
        assert!(!d.already_commented("abc"));
    }

    #[test]
    fn remembered_videos_are_capped_but_keep_the_newest() {
        let mut d = data();
        for i in 0..(MAX_REMEMBERED + 10) {
            d.mark_commented(&format!("v{i}"));
        }
        d.normalize();
        assert_eq!(d.commented_videos.len(), MAX_REMEMBERED);
        assert!(d.already_commented(&format!("v{}", MAX_REMEMBERED + 9)));
        assert!(!d.already_commented("v0"));
    }

    #[test]
    fn letters_and_titles_are_edited_by_hand() {
        let mut d = data();
        let a = d.groups[0].id.clone();
        d.set_letter(&a, "  ж ");
        assert_eq!(d.groups[0].letter, "Ж");
        d.set_letter(&a, "   ");
        assert_eq!(d.groups[0].letter, "Ж");
        d.set_title(&a, "  смішні коментарі ");
        assert_eq!(Data::label(&d.groups[0]), "Ж · смішні коментарі");
    }

    #[test]
    fn old_or_partial_files_still_load() {
        let d: Data = serde_json::from_str("{}").unwrap();
        assert!(d.groups.is_empty() && !d.confirm_first);
        let d: Data = serde_json::from_str(r#"{"commented_videos":["a"],"unknown":1}"#).unwrap();
        assert_eq!(d.commented_videos, vec!["a".to_string()]);
    }

    #[test]
    fn a_second_comment_has_to_wait() {
        // one test: the slot is shared state
        assert_eq!(begin(), Ok(()));
        assert_eq!(begin(), Err(Wait::Busy));
        finish(true);
        assert!(matches!(begin(), Err(Wait::Cooldown(s)) if s >= 1 && s <= 21));
        // a failed attempt gives the slot back without starting a pause
        *LAST_SENT.lock().unwrap() = None;
        assert_eq!(begin(), Ok(()));
        finish(false);
        assert_eq!(begin(), Ok(()));
        finish(false);
    }
}
