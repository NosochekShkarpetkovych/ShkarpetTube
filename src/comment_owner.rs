use crate::api::types::Comment;

fn normalize_handle(value: &str) -> Option<String> {
    let value = value.trim().strip_prefix('@').unwrap_or(value.trim());
    (!value.is_empty()).then(|| value.to_lowercase())
}

/// Determines ownership using the active YouTube channel ID whenever available.
///
/// Older responses may omit the ID. In that case, only accept a literal @handle
/// author that matches the active channel handle. A display name or Google
/// account name is not sufficient proof that the comment belongs to this channel.
pub(crate) fn comment_owned_by_account(
    comment: &Comment,
    channel_id: Option<&str>,
    channel_handle: Option<&str>,
) -> bool {
    if let Some(channel_id) = channel_id {
        return comment.author_id.as_deref() == Some(channel_id);
    }

    let Some(author_handle) = comment.author.trim().strip_prefix('@') else {
        return false;
    };
    let Some(active_handle) = channel_handle.and_then(normalize_handle) else {
        return false;
    };
    normalize_handle(author_handle).as_deref() == Some(active_handle.as_str())
}

#[cfg(test)]
mod tests {
    use super::comment_owned_by_account;
    use crate::api::types::Comment;

    #[test]
    fn channel_id_is_authoritative_over_the_handle_fallback() {
        let comment = Comment {
            author: "My public channel".into(),
            author_id: Some("UC-owner".into()),
            ..Default::default()
        };
        assert!(comment_owned_by_account(&comment, Some("UC-owner"), Some("@different-handle")));
        assert!(!comment_owned_by_account(&comment, Some("UC-other"), Some("@my-public-channel")));
    }

    #[test]
    fn legacy_fallback_requires_a_literal_matching_handle() {
        let comment = Comment {
            author: "@My-Public-Channel".into(),
            ..Default::default()
        };
        assert!(comment_owned_by_account(&comment, None, Some("@my-public-channel")));
        assert!(comment_owned_by_account(&comment, None, Some("my-public-channel")));
        assert!(!comment_owned_by_account(&comment, None, Some("@mypublicchannel")));
        assert!(!comment_owned_by_account(&comment, None, Some("@someone-else")));
    }

    #[test]
    fn display_name_never_matches_a_handle_without_channel_id() {
        let comment = Comment {
            author: "My public channel".into(),
            ..Default::default()
        };
        assert!(!comment_owned_by_account(&comment, None, Some("@my-public-channel")));
        assert!(!comment_owned_by_account(&comment, None, Some("My public channel")));
    }

    #[test]
    fn empty_or_non_handle_identity_fails_closed() {
        let empty = Comment { author: "@".into(), ..Default::default() };
        let display = Comment { author: "✨".into(), ..Default::default() };
        assert!(!comment_owned_by_account(&empty, None, Some("@")));
        assert!(!comment_owned_by_account(&display, None, Some("@")));
        assert!(!comment_owned_by_account(&empty, None, None));
    }
}
