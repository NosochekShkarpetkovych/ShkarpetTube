use crate::api::types::Comment;

fn normalize_identity(value: &str) -> String {
    value.trim()
        .trim_start_matches('@')
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Determines ownership by the active YouTube channel ID. Older account-menu
/// responses may omit it, so retain a normalized display-name/handle fallback.
pub(crate) fn comment_owned_by_account(
    comment: &Comment,
    channel_id: Option<&str>,
    account_name: Option<&str>,
    channel_handle: Option<&str>,
) -> bool {
    if let Some(channel_id) = channel_id {
        return comment.author_id.as_deref() == Some(channel_id);
    }

    let author = normalize_identity(&comment.author);
    [account_name, channel_handle]
        .into_iter()
        .flatten()
        .any(|name| normalize_identity(name) == author)
}

#[cfg(test)]
mod tests {
    use super::comment_owned_by_account;
    use crate::api::types::Comment;

    #[test]
    fn channel_id_takes_precedence_over_different_google_account_name() {
        let comment = Comment {
            author: "My public channel".into(),
            author_id: Some("UC-owner".into()),
            ..Default::default()
        };
        assert!(comment_owned_by_account(&comment, Some("UC-owner"), Some("Google account name"), None));
        assert!(!comment_owned_by_account(&comment, Some("UC-other"), Some("My public channel"), None));
    }

    #[test]
    fn legacy_account_identity_falls_back_to_normalized_handle_or_name() {
        let comment = Comment { author: "My public channel".into(), ..Default::default() };
        assert!(comment_owned_by_account(&comment, None, Some(" my PUBLIC channel "), None));
        assert!(comment_owned_by_account(&comment, None, None, Some("@My-Public-Channel")));
        assert!(!comment_owned_by_account(&comment, None, Some("Someone else"), None));
    }
}
