use crate::api::types::{FeedVideoMetadata, VideoItem};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq)]
pub enum JobStatus {
    Queued,
    Running,
    Done(String),
    Failed(String),
    Cancelled,
}

#[derive(Clone)]
pub struct Job {
    pub id: u64,
    pub video: VideoItem,
    pub format: String,
    pub status: JobStatus,
    pub progress: f32,
    pub detail: String,
    pub cancel: Arc<AtomicBool>,
}

pub(crate) const DOWNLOAD_HISTORY_LIMIT: usize = 500;

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Saved {
    pub(crate) video: VideoItem,
    pub(crate) format: String,
    pub(crate) path: Option<String>,
    pub(crate) error: Option<String>,
}

pub(crate) struct BoundedSavedHistory(pub(crate) VecDeque<Saved>);

impl<'de> serde::Deserialize<'de> for BoundedSavedHistory {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct BoundedHistoryVisitor;
        impl<'de> serde::de::Visitor<'de> for BoundedHistoryVisitor {
            type Value = BoundedSavedHistory;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a sequence of saved download jobs")
            }

            fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let mut recent = VecDeque::with_capacity(DOWNLOAD_HISTORY_LIMIT);
                while let Some(saved) = sequence.next_element::<Saved>()? {
                    if recent.len() == DOWNLOAD_HISTORY_LIMIT {
                        recent.pop_front();
                    }
                    recent.push_back(saved);
                }
                Ok(BoundedSavedHistory(recent))
            }
        }
        deserializer.deserialize_seq(BoundedHistoryVisitor)
    }
}

pub(crate) const DOWNLOAD_HISTORY_PRUNE_INTERVAL: usize = 100;

/// Download cards and history need only the compact fields, not the long description.
pub(crate) fn compact_download_video(video: &VideoItem) -> VideoItem {
    let mut compact = FeedVideoMetadata::from_video(video).into_video();
    compact.feedback_token = None;
    compact
}

/// Keep every queued/running job and only the most recent completed history.
pub(crate) fn prune_completed_history(jobs: &mut Vec<Job>, limit: usize) {
    let finished = jobs.iter().filter(|job| !matches!(job.status, JobStatus::Queued | JobStatus::Running)).count();
    let mut excess = finished.saturating_sub(limit);
    if excess == 0 {
        return;
    }
    jobs.retain(|job| {
        if matches!(job.status, JobStatus::Queued | JobStatus::Running) {
            true
        } else if excess > 0 {
            excess -= 1;
            false
        } else {
            true
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{compact_download_video, prune_completed_history, Job, JobStatus};
    use crate::api::types::VideoItem;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    fn job(id: u64, status: JobStatus) -> Job {
        Job {
            id,
            video: VideoItem { id: format!("video-{id}"), ..Default::default() },
            format: "1080".into(),
            status,
            progress: 0.0,
            detail: String::new(),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn download_models_drop_full_description_and_session_feedback_tokens() {
        let video = VideoItem {
            id: "video-id".into(),
            title: "Title".into(),
            channel_name: "Channel".into(),
            thumbnail: "thumb".into(),
            description_snippet: Some("a long description".into()),
            feedback_token: Some("session-token".into()),
            duration_secs: Some(120),
            ..Default::default()
        };
        let compact = compact_download_video(&video);
        assert_eq!(compact.id, "video-id");
        assert_eq!(compact.title, "Title");
        assert_eq!(compact.channel_name, "Channel");
        assert_eq!(compact.thumbnail, "thumb");
        assert_eq!(compact.duration_secs, Some(120));
        assert!(compact.description_snippet.is_none());
        assert!(compact.feedback_token.is_none());
    }

    #[test]
    fn completed_history_is_bounded_without_dropping_active_jobs() {
        let mut jobs = vec![
            job(1, JobStatus::Done("one.mp4".into())),
            job(2, JobStatus::Queued),
            job(3, JobStatus::Failed("failed".into())),
            job(4, JobStatus::Running),
            job(5, JobStatus::Cancelled),
            job(6, JobStatus::Done("six.mp4".into())),
        ];
        prune_completed_history(&mut jobs, 2);
        assert_eq!(jobs.iter().map(|job| job.id).collect::<Vec<_>>(), vec![2, 4, 5, 6]);
    }
}
