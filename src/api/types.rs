use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct VideoItem {
    pub id: String,
    pub title: String,
    pub channel_name: String,
    pub channel_id: Option<String>,
    pub channel_avatar: Option<String>,
    pub thumbnail: String,
    pub compact_thumbnail: Option<String>,
    pub duration_text: Option<String>,
    pub duration_secs: Option<u64>,
    pub views_text: Option<String>,
    pub published_text: Option<String>,
    /// Approximate unix timestamp derived from published_text (or exact from RSS).
    pub published_ts: Option<i64>,
    pub description_snippet: Option<String>,
    pub is_live: bool,
    pub is_short: bool,
    pub is_upcoming: bool,
    /// Set when the card stands for a show (podcast, series): the playlist of its
    /// episodes, which is what opening the card should show.
    pub playlist_id: Option<String>,
    /// Only channel members can watch it (youtube.com's green "Members only" label).
    #[serde(default)]
    pub is_members_only: bool,
    /// youtube.com's "Not interested" feedback token from this item's menu. It
    /// is tied to the session that fetched the page, so it is never saved.
    #[serde(skip)]
    pub feedback_token: Option<String>,
}

/// Compact data needed to keep a feed row visible without retaining its full
/// VideoItem (notably the longer description snippet). Full models live in SQLite
/// and are hydrated only when a row is rendered or a bulk action is requested.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FeedVideoMetadata {
    pub id: String,
    pub title: String,
    pub channel_name: String,
    pub channel_id: Option<String>,
    pub channel_avatar: Option<String>,
    pub thumbnail: String,
    pub compact_thumbnail: Option<String>,
    pub duration_text: Option<String>,
    pub duration_secs: Option<u64>,
    pub views_text: Option<String>,
    pub published_text: Option<String>,
    pub published_ts: Option<i64>,
    pub is_live: bool,
    pub is_short: bool,
    pub is_upcoming: bool,
    pub playlist_id: Option<String>,
    pub is_members_only: bool,
    /// Kept only for the current session; never written to the feed metadata cache.
    #[serde(skip)]
    pub feedback_token: Option<String>,
}

impl FeedVideoMetadata {
    pub fn from_video(video: &VideoItem) -> Self {
        Self {
            id: video.id.clone(),
            title: video.title.clone(),
            channel_name: video.channel_name.clone(),
            channel_id: video.channel_id.clone(),
            channel_avatar: video.channel_avatar.clone(),
            thumbnail: video.thumbnail.clone(),
            compact_thumbnail: video.compact_thumbnail.clone(),
            duration_text: video.duration_text.clone(),
            duration_secs: video.duration_secs,
            views_text: video.views_text.clone(),
            published_text: video.published_text.clone(),
            published_ts: video.published_ts,
            is_live: video.is_live,
            is_short: video.is_short,
            is_upcoming: video.is_upcoming,
            playlist_id: video.playlist_id.clone(),
            is_members_only: video.is_members_only,
            feedback_token: video.feedback_token.clone(),
        }
    }

    /// A lightweight fallback for rendering if the full-model cache was evicted.
    pub fn into_video(self) -> VideoItem {
        VideoItem {
            id: self.id,
            title: self.title,
            channel_name: self.channel_name,
            channel_id: self.channel_id,
            channel_avatar: self.channel_avatar,
            thumbnail: self.thumbnail,
            compact_thumbnail: self.compact_thumbnail,
            duration_text: self.duration_text,
            duration_secs: self.duration_secs,
            views_text: self.views_text,
            published_text: self.published_text,
            published_ts: self.published_ts,
            is_live: self.is_live,
            is_short: self.is_short,
            is_upcoming: self.is_upcoming,
            playlist_id: self.playlist_id,
            is_members_only: self.is_members_only,
            feedback_token: self.feedback_token,
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChannelItem {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub handle: Option<String>,
    pub subscribers_text: Option<String>,
    pub video_count_text: Option<String>,
    pub description: Option<String>,
    /// Rich command-run links inside the channel description.
    pub description_links: Vec<DescriptionLink>,
    /// Public URLs supplied by the channel owner.
    pub external_links: Vec<ChannelExternalLink>,
    /// Facts shown in the expanded channel description when YouTube supplies them.
    pub view_count_text: Option<String>,
    pub country_text: Option<String>,
    pub joined_text: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChannelExternalLink {
    pub title: String,
    /// The short destination text shown by YouTube (for example, a vanity URL).
    pub display: String,
    /// The unwrapped, validated HTTP(S) destination.
    pub url: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PlaylistItem {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<String>,
    pub channel_name: Option<String>,
    pub channel_id: Option<String>,
    pub video_count_text: Option<String>,
    pub first_video_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Item {
    Video(VideoItem),
    Channel(ChannelItem),
    Playlist(PlaylistItem),
}

impl Item {
    pub fn as_video(&self) -> Option<&VideoItem> {
        match self {
            Item::Video(v) => Some(v),
            _ => None,
        }
    }
}

/// Metadata-first representation of a Home row. Channel and playlist cards are
/// already lightweight; video cards keep only their visible fields while the
/// corresponding full VideoItem is backed by SQLite.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum HomeFeedEntry {
    Video(FeedVideoMetadata),
    Channel(ChannelItem),
    Playlist(PlaylistItem),
}

impl HomeFeedEntry {
    pub fn from_item(item: Item) -> Self {
        match item {
            Item::Video(video) => Self::Video(FeedVideoMetadata::from_video(&video)),
            Item::Channel(channel) => Self::Channel(channel),
            Item::Playlist(playlist) => Self::Playlist(playlist),
        }
    }

    pub fn video_metadata(&self) -> Option<&FeedVideoMetadata> {
        match self {
            Self::Video(video) => Some(video),
            _ => None,
        }
    }

    /// Rebuild a card Item from compact metadata and, when present, its full
    /// SQLite-backed model. Session feedback tokens always come from live metadata.
    pub fn into_item(self, full_video: Option<VideoItem>) -> Item {
        match self {
            Self::Video(metadata) => {
                let session_token = metadata.feedback_token.clone();
                let mut video = full_video.unwrap_or_else(|| metadata.into_video());
                if session_token.is_some() {
                    video.feedback_token = session_token;
                }
                Item::Video(video)
            }
            Self::Channel(channel) => Item::Channel(channel),
            Self::Playlist(playlist) => Item::Playlist(playlist),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub items: Vec<Item>,
    pub continuation: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Chapter {
    pub title: String,
    pub start: f64,
    pub thumbnail: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct WatchInfo {
    pub id: String,
    pub title: String,
    pub views_text: String,
    pub date_text: String,
    pub likes_text: Option<String>,
    pub description: String,
    pub description_links: Vec<DescriptionLink>,
    pub channel: ChannelItem,
    pub chapters: Vec<Chapter>,
    /// "Most replayed" graph: (start s, duration s, intensity 0..1)
    pub heatmap: Vec<(f64, f64, f32)>,
    pub related: Vec<Item>,
    pub related_continuation: Option<String>,
    pub comments_token: Option<String>,
    /// "Top" / "Newest" comment sort tokens (from the comments panel header)
    pub comments_sort: (Option<String>, Option<String>),
    pub comment_count_text: Option<String>,
    pub is_live: bool,
    /// Live chat continuation tokens for a running stream: (top chat, all messages).
    pub live_chat: Option<(String, String)>,
    /// When watching in a playlist context.
    pub playlist: Option<WatchPlaylist>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DescriptionLink {
    pub range: std::ops::Range<usize>,
    pub url: String,
}

#[derive(Clone, Debug, Default)]
pub struct WatchPlaylist {
    /// YouTube's playlist id; kept with the API payload for links and history.
    #[allow(dead_code)]
    pub id: String,
    pub title: String,
    pub items: Vec<VideoItem>,
}

#[derive(Clone, Debug, Default)]
pub struct Comment {
    pub id: String,
    pub author: String,
    pub author_id: Option<String>,
    pub author_avatar: Option<String>,
    pub text: String,
    pub published: String,
    pub likes: String,
    pub reply_count: String,
    pub replies_token: Option<String>,
    pub is_creator: bool,
    pub is_verified: bool,
    pub is_pinned: bool,
    pub hearted: bool,
    /// Channel emojis in the text: (shortcut as written, e.g. ":_wave:", image URL)
    pub emojis: Vec<(String, String)>,
    /// GIF or sticker posted with the comment: (URL, width / height)
    pub image: Option<(String, f32)>,
    pub(crate) actions: CommentActions,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CommentActions {
    pub like: Vec<String>,
    pub unlike: Vec<String>,
    pub reply: Option<String>,
    pub liked: bool,
    pub unliked_count: String,
    pub liked_count: String,
}

#[derive(Clone, Debug, Default)]
pub struct CommentPage {
    pub comments: Vec<Comment>,
    pub continuation: Option<String>,
    pub count_text: Option<String>,
    pub sort_top_token: Option<String>,
    pub sort_new_token: Option<String>,
    pub(crate) create_params: Option<String>,
    pub(crate) account: Option<std::sync::Arc<()>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ChannelTab {
    pub title: String,
    /// what the tab is, whatever language its title is in: the last part of its
    /// URL ("featured", "videos", "shorts", "streams", "playlists", …)
    pub kind: String,
    pub params: Option<String>,
    /// whether YouTube marks this tab as selected; kept for channel-page UI.
    #[allow(dead_code)]
    pub selected: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ChannelPage {
    pub info: ChannelItem,
    pub banner: Option<String>,
    pub tabs: Vec<ChannelTab>,
    pub page: Page,
    /// the tab's sort chips (Latest, Popular, Oldest), each with the
    /// continuation that loads the tab sorted that way
    pub sort_chips: Vec<SortChip>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SortChip {
    pub title: String,
    pub token: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistPage {
    pub info: PlaylistItem,
    pub description: Option<String>,
    pub videos: Vec<VideoItem>,
    pub continuation: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct StreamFormat {
    /// YouTube's format id; kept for diagnostics and format-specific features.
    #[allow(dead_code)]
    pub itag: u32,
    pub url: String,
    pub mime: String,
    pub codecs: String,
    pub bitrate: u64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub quality_label: String,
    pub audio_language: Option<String>,
    pub audio_default: bool,
    pub content_length: Option<u64>,
    pub is_audio: bool,
    pub is_muxed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CaptionTrack {
    pub json3_url: Option<String>,
    /// YouTube's native format, with the pens and positions of styled tracks.
    pub srv3_url: Option<String>,
    pub lang: String,
    pub name: String,
    pub url: String,
    pub auto: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Storyboard {
    pub url_template: String,
    pub width: u32,
    pub height: u32,
    pub count: u32,
    pub cols: u32,
    pub rows: u32,
    pub interval_ms: u32,
}

impl Storyboard {
    /// Returns (sheet url, column, row) for a time.
    pub fn frame_at(&self, secs: f64, duration: f64) -> Option<(String, u32, u32)> {
        if self.count == 0 || self.cols == 0 || self.rows == 0 {
            return None;
        }
        let idx = if self.interval_ms > 0 {
            ((secs * 1000.0) / self.interval_ms as f64) as u32
        } else if duration > 0.0 {
            ((secs / duration) * self.count as f64) as u32
        } else {
            0
        };
        let idx = idx.min(self.count - 1);
        let per = self.cols * self.rows;
        let sheet = idx / per;
        let within = idx % per;
        Some((self.url_template.replace("$M", &sheet.to_string()), within % self.cols, within / self.cols))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndScreenTarget {
    Video { id: String, playlist_id: Option<String> },
    Playlist { id: String, video_id: Option<String> },
    Channel { id: String },
}

#[derive(Clone, Debug)]
pub struct EndScreenElement {
    pub style: String,
    pub title: String,
    pub image: Option<String>,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub aspect_ratio: f32,
    pub start_secs: f64,
    pub end_secs: f64,
    pub target: Option<EndScreenTarget>,
}

#[derive(Clone, Debug, Default)]
pub struct StreamInfo {
    /// YouTube's video id; kept with the API payload for links and history.
    #[allow(dead_code)]
    pub id: String,
    pub title: String,
    pub author: String,
    pub channel_id: String,
    pub length_secs: u64,
    /// view count from the API; kept for video details that show it.
    #[allow(dead_code)]
    pub view_count: Option<u64>,
    pub description: String,
    pub is_live: bool,
    pub hls_url: Option<String>,
    pub video: Vec<StreamFormat>,
    pub audio: Vec<StreamFormat>,
    pub muxed: Vec<StreamFormat>,
    pub captions: Vec<CaptionTrack>,
    /// Original audio language code detected from stream/HLS/yt-dlp metadata, if available.
    pub original_language: Option<String>,
    /// Default caption track index for the original audio track, if reported by YouTube.
    pub default_caption_index: Option<usize>,
    pub storyboard: Option<Storyboard>,
    /// YouTube's static loudness offset in dB: positive when the track is louder
    /// than the playback reference and should be turned down.
    pub loudness_db: Option<f64>,
    pub source: &'static str,
    /// Play `hls_url` (through the proxy); `video` then only lists the HLS
    /// variants so the quality menu has something to offer.
    pub hls_only: bool,
    pub endscreen: Vec<EndScreenElement>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ChatRole {
    #[default]
    Viewer,
    Member,
    Moderator,
    Owner,
}

#[derive(Clone, Debug, Default)]
pub struct ChatMessage {
    pub id: String,
    pub author: String,
    pub author_photo: Option<String>,
    pub text: String,
    pub role: ChatRole,
    pub verified: bool,
    /// Super Chat amount ("₹100.00")
    pub paid: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ChatBatch {
    pub messages: Vec<ChatMessage>,
    pub next: Option<String>,
    /// how long to wait before asking for more
    pub timeout_ms: u64,
}

#[cfg(test)]
mod feed_video_metadata_tests {
    use super::{FeedVideoMetadata, VideoItem};

    #[test]
    fn metadata_keeps_card_fields_without_full_description_or_session_token() {
        let video = VideoItem {
            id: "video".into(),
            title: "Title".into(),
            channel_name: "Channel".into(),
            channel_id: Some("UC123".into()),
            channel_avatar: Some("avatar".into()),
            thumbnail: "thumb".into(),
            description_snippet: Some("large description".into()),
            feedback_token: Some("session token".into()),
            is_short: true,
            ..Default::default()
        };
        let metadata = FeedVideoMetadata::from_video(&video);
        assert_eq!(metadata.title, "Title");
        assert_eq!(metadata.channel_avatar.as_deref(), Some("avatar"));
        assert_eq!(metadata.feedback_token.as_deref(), Some("session token"));
        let serialized = serde_json::to_string(&metadata).unwrap();
        assert!(!serialized.contains("large description"));
        assert!(!serialized.contains("session token"));

        let restored = FeedVideoMetadata::from_video(&video).into_video();
        assert_eq!(restored.id, video.id);
        assert_eq!(restored.title, video.title);
        assert_eq!(restored.description_snippet, None);
        assert_eq!(restored.feedback_token.as_deref(), Some("session token"));
    }
}


#[cfg(test)]
mod home_feed_entry_tests {
    use super::{ChannelItem, HomeFeedEntry, Item, PlaylistItem, VideoItem};

    #[test]
    fn video_entry_omits_heavy_and_session_only_fields_but_restores_live_token() {
        let video = VideoItem {
            id: "home-video".into(),
            title: "Home title".into(),
            description_snippet: Some("long description".into()),
            feedback_token: Some("live-session-token".into()),
            ..Default::default()
        };
        let entry = HomeFeedEntry::from_item(Item::Video(video));
        let json = serde_json::to_string(&entry).unwrap();
        assert!(!json.contains("long description"));
        assert!(!json.contains("live-session-token"));

        let restored_entry: HomeFeedEntry = serde_json::from_str(&json).unwrap();
        let full = VideoItem {
            id: "home-video".into(),
            description_snippet: Some("backed description".into()),
            ..Default::default()
        };
        let Item::Video(restored) = restored_entry.into_item(Some(full)) else {
            panic!("video entry changed card type");
        };
        assert_eq!(restored.description_snippet.as_deref(), Some("backed description"));
        assert_eq!(restored.feedback_token, None);

        let live_entry = HomeFeedEntry::from_item(Item::Video(VideoItem {
            id: "home-video".into(),
            feedback_token: Some("live-session-token".into()),
            ..Default::default()
        }));
        let Item::Video(live) = live_entry.into_item(Some(VideoItem { id: "home-video".into(), ..Default::default() })) else {
            panic!("video entry changed card type");
        };
        assert_eq!(live.feedback_token.as_deref(), Some("live-session-token"));
    }

    #[test]
    fn channel_and_playlist_entries_keep_their_card_types() {
        let channel = HomeFeedEntry::from_item(Item::Channel(ChannelItem {
            id: "UC123".into(),
            name: "Channel".into(),
            ..Default::default()
        }));
        assert!(matches!(channel.clone().into_item(None), Item::Channel(_)));
        let playlist = HomeFeedEntry::from_item(Item::Playlist(PlaylistItem {
            id: "PL123".into(),
            title: "Playlist".into(),
            ..Default::default()
        }));
        assert!(matches!(playlist.clone().into_item(None), Item::Playlist(_)));
        let restored: HomeFeedEntry = serde_json::from_str(&serde_json::to_string(&playlist).unwrap()).unwrap();
        assert_eq!(restored, playlist);
    }
}
