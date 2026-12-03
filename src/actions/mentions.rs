//! @mentions: a fan named in a post or comment hears about it (docs/14).
//!
//! `resources/js/lib/hashtags.ts` reads mentions the same way, so the website links exactly the
//! handles this file finds. Change both together.

use laravel::db;

use crate::actions::hashtags;
use crate::actions::notifications::{self, About};
use crate::models::User;

/// At most this many fans are told about one post or comment, so a post can't be used to ping a
/// crowd.
pub const MAX_PER_TEXT: usize = 10;

/// The handles mentioned in a text, lowercase, first ten distinct, in order of appearance.
///
/// A mention is `@` or `＠` followed by a handle's characters (letters, digits, `_` and `.`,
/// matched without case). The `@` must start the text or follow something that isn't part of a
/// word, so an email address isn't a mention, and nothing inside a web address is one. A full stop
/// at the end belongs to the sentence, not the handle. Handles are ASCII, so `@aikoさん` mentions
/// `aiko`. A run that is too short or too long to be a handle isn't a mention.
pub fn parse(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut handles: Vec<String> = Vec::new();
    let mut at = 0;

    while at < chars.len() && handles.len() < MAX_PER_TEXT {
        let url = hashtags::url_length(&chars[at..]);
        if url > 0 {
            at += url;
            continue;
        }

        let opens = matches!(chars[at], '@' | '＠') && (at == 0 || !joins(chars[at - 1]));
        if !opens {
            at += 1;
            continue;
        }

        let start = at + 1;
        let run = chars[start..].iter().take_while(|c| is_handle_char(**c)).count();
        let handle: String = chars[start..start + run]
            .iter()
            .collect::<String>()
            .trim_end_matches('.')
            .to_ascii_lowercase();
        if (3..=30).contains(&handle.len()) && run <= 30 && !handles.contains(&handle) {
            handles.push(handle);
        }
        at = start + run;
    }

    handles
}

fn is_handle_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

fn joins(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | '@' | '＠' | '&')
}

/// Tells the fans a new post or comment mentions. Runs inside the write's own transaction. Unknown
/// handles and banned fans are skipped; the author never hears about themselves.
///
/// Track C: only fans who may read the post hear about it. A private club's post tells its members
/// only, and a suspended club's or page's nobody. A post written as a page tells nobody: the bell
/// names who did it, and who manages a page is private.
pub async fn notify(author: &User, text: &str, about: About) -> laravel::Result<()> {
    let handles = parse(text);
    if handles.is_empty() {
        return Ok(());
    }
    // Handles contain only letters, digits, `_` and `.`, so a comma can't occur inside one.
    let list = handles.join(",");
    let (post_id, in_post) = match about {
        About::PostMention { post_id } => (Some(post_id), true),
        About::CommentMention { post_id, .. } => (Some(post_id), false),
        _ => (None, false),
    };
    let recipients: Vec<i64> = db::query!(
        "SELECT u.id FROM users u WHERE u.handle = ANY(string_to_array({list}, ',')) AND u.banned_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM posts p WHERE p.id = {post_id} AND ( \
                ({in_post} AND p.page_id IS NOT NULL) \
             OR EXISTS (SELECT 1 FROM pages pg WHERE pg.id = p.page_id AND pg.suspended_at IS NOT NULL) \
             OR EXISTS (SELECT 1 FROM clubs c WHERE c.id = p.club_id AND (c.suspended_at IS NOT NULL \
                  OR (c.visibility = 'private' AND NOT EXISTS (SELECT 1 FROM club_members m \
                      WHERE m.club_id = c.id AND m.user_id = u.id)))))) \
         ORDER BY u.id"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<i64>(0))
    .collect::<laravel::Result<_>>()?;
    for recipient in recipients {
        notifications::notify(recipient, author, about).await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_are_found() {
        assert_eq!(parse("@aiko hi"), ["aiko"]);
        assert_eq!(parse("thanks @Aiko.Fan."), ["aiko.fan"]);
        assert_eq!(parse("(@ren_s) and ＠mio"), ["ren_s", "mio"]);
        assert_eq!(parse("@aikoさん、ありがとう"), ["aiko"]);
        assert_eq!(parse("@aiko @aiko @AIKO"), ["aiko"]);
    }

    #[test]
    fn non_mentions_are_skipped() {
        assert!(parse("mail me at aiko@koma.test").is_empty());
        assert!(parse("https://example.com/@aiko").is_empty());
        assert!(parse("@ab is too short, @@aiko is doubled").is_empty());
        assert!(parse("@abcdefghijklmnopqrstuvwxyz12345 is too long").is_empty());
        assert!(parse("@ alone").is_empty());
    }

    #[test]
    fn at_most_ten() {
        let text = (0..12).map(|n| format!("@fan{n:03}")).collect::<Vec<_>>().join(" ");
        assert_eq!(parse(&text).len(), MAX_PER_TEXT);
    }
}
