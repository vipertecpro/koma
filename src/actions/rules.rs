//! Rules: words, sites and spoiler keywords staff don't want posted, checked whenever a post or a
//! comment is written. Each rule either **refuses** (the fan is told what to change and nothing is
//! kept) or **holds** (it's kept, hidden from everyone but its author and staff, and a report waits
//! on the Proof desk).
//!
//! - **Words** match whole words in languages that put spaces between them, so "ass" doesn't catch
//!   "classic", and anywhere in Chinese, Japanese, Korean, Thai and the like, which don't.
//! - **Links** match a site and everything under it: a rule for `example.com` catches
//!   `https://www.example.com/x`, `shop.example.com` and a bare `example.com/x`.
//! - **Spoiler keywords** match like words, but only when the spoiler switch is off: turning it on
//!   is all a fan needs to do.
//!
//! Text is compared folded: lower case, full-width letters as ordinary ones, runs of spaces as one.
//! A refusal names the word or site so the fan can fix it; a hold never says which rule caught it,
//! so the list can't be probed for gaps.
//!
//! See docs/17-the-proof-desk.md.

use laravel::db;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::decisions::Kind;
use crate::actions::{audit, comments, posts};
use crate::models::{Comment, Post, User};

/// The kinds of rule, in the order the rules page lists them. `rules_kind_check` holds the same.
pub const KINDS: [&str; 3] = ["word", "link", "spoiler"];

/// How many rules Koma keeps. Every post and comment is checked against all of them.
pub const RULE_LIMIT: i64 = 500;

/// The longest word, phrase or site a rule can hold. `rules_pattern_length` holds the same.
pub const PATTERN_LIMIT: usize = 100;

/// What the author of a held post or comment is told.
pub const HELD_MESSAGE: &str =
    "Held for a moderator: something in it matched one of Koma's rules. Only you can see it until they've looked.";

#[derive(Clone, Debug, db::FromRow)]
pub struct Rule {
    pub id: i64,
    pub kind: String,
    pub pattern: String,
    pub action: String,
}

/// The rule that held something, for filing its report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub rule_id: i64,
    pub kind: String,
    pub pattern: String,
}

impl Hold {
    /// The report reason it files under, so the queue sorts it with fans' reports.
    pub fn reason(&self) -> &'static str {
        match self.kind.as_str() {
            "link" => "spam",
            "spoiler" => "spoiler",
            _ => "other",
        }
    }

    /// What staff read on the case page. Fans never see it.
    pub fn note(&self) -> String {
        match self.kind.as_str() {
            "link" => format!("Held by the link rule for {}.", self.pattern),
            "spoiler" => format!(
                "Held by the spoiler keyword “{}”: the spoiler switch was off.",
                self.pattern
            ),
            _ => format!("Held by the word rule “{}”.", self.pattern),
        }
    }
}

/// What the rules make of a text.
#[derive(Debug, PartialEq, Eq)]
pub enum Judgement {
    Allow,
    /// Refused, with what to tell the fan.
    Refuse(String),
    Hold(Hold),
}

/// Checks what a fan wrote against every rule. A refusal comes back as a validation error on
/// `body`; a hold comes back for the caller to write the post or comment held and file it.
/// `spoiler` is whether the text is already behind a spoiler shield.
pub async fn check(text: &str, spoiler: bool) -> laravel::Result<Option<Hold>> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let rules = db::query!("SELECT id, kind, pattern, action FROM rules ORDER BY id")
        .select_as::<Rule>()
        .await?;

    match judge(&rules, text, spoiler) {
        Judgement::Allow => Ok(None),
        Judgement::Refuse(message) => invalid!(body => message),
        Judgement::Hold(hold) => Ok(Some(hold)),
    }
}

/// The rules' verdict on a text, without the database. A refusal beats a hold, so a fan is told
/// to fix what they can; words come before links, links before spoiler keywords, and older rules
/// before newer ones.
pub fn judge(rules: &[Rule], text: &str, spoiler: bool) -> Judgement {
    let folded = fold(text);
    let hosts = hosts(text);
    let order = |kind: &str| KINDS.iter().position(|known| *known == kind).unwrap_or(KINDS.len());
    let mut matched: Vec<&Rule> = rules
        .iter()
        .filter(|rule| match rule.kind.as_str() {
            "word" => found(&folded, &rule.pattern),
            "link" => hosts.iter().any(|host| under(host, &rule.pattern)),
            "spoiler" => !spoiler && found(&folded, &rule.pattern),
            _ => false,
        })
        .collect();
    matched.sort_by_key(|rule| (rule.action != "refuse", order(&rule.kind), rule.id));

    match matched.first() {
        None => Judgement::Allow,
        Some(rule) if rule.action == "refuse" => Judgement::Refuse(match rule.kind.as_str() {
            "link" => format!(
                "Links to {} aren't allowed on Koma. Take the link out and try again.",
                rule.pattern
            ),
            "spoiler" => format!(
                "This mentions “{}”, which gives a story away. Turn on the spoiler switch to post it.",
                rule.pattern
            ),
            _ => format!("Koma doesn't allow “{}”. Take it out and try again.", rule.pattern),
        }),
        Some(rule) => Judgement::Hold(Hold {
            rule_id: rule.id,
            kind: rule.kind.clone(),
            pattern: rule.pattern.clone(),
        }),
    }
}

/// Files the report a hold waits under. Call it in the transaction that writes the post or
/// comment. A rule deleted in the meantime leaves `rule_id` empty rather than failing the write.
pub async fn file(hold: &Hold, target_type: &str, target_id: i64, author_id: i64, text: &str) -> laravel::Result<()> {
    let (rule_id, reason, note) = (hold.rule_id, hold.reason(), hold.note());
    let excerpt: String = text.chars().take(1000).collect();
    db::query!(
        "INSERT INTO reports (target_type, target_id, target_user_id, reason, note, excerpt, held, rule_id) \
         VALUES ({target_type}, {target_id}, {author_id}, {reason}, {note}, {excerpt}, true, \
                 (SELECT id FROM rules WHERE id = {rule_id}))"
    )
    .statement()
    .await?;

    Ok(())
}

/// Puts a held post or comment up, when a moderator dismisses its hold or only warns. Returns the
/// post whose pictures go back on the public disk once the decision commits. Something no longer
/// held (restored from The Desk already, or deleted by its author) is left as it is.
pub async fn release(kind: Kind, id: i64) -> laravel::Result<Option<i64>> {
    match kind {
        Kind::Post => {
            let held = db::query!("SELECT held FROM posts WHERE id = {id}")
                .scalar::<bool>()
                .await?;
            match (held, Post::find(id).await?) {
                (Some(true), Some(post)) => {
                    posts::restore(&post).await?;
                    Ok(Some(post.id))
                }
                _ => Ok(None),
            }
        }
        Kind::Comment => {
            let held = db::query!("SELECT held FROM comments WHERE id = {id}")
                .scalar::<bool>()
                .await?;
            if let (Some(true), Some(comment)) = (held, Comment::find(id).await?) {
                comments::restore(&comment).await?;
            }
            Ok(None)
        }
        Kind::User | Kind::Message => Ok(None),
    }
}

/// A rule as staff add it on the rules page.
#[laravel::input]
#[validate(authenticated)]
pub struct RuleForm {
    #[validate(required, one_of("word", "link", "spoiler"))]
    pub kind: String,
    /// Checked again after folding, against `PATTERN_LIMIT`.
    #[validate(required, max_length(200))]
    pub pattern: String,
    #[validate(required, one_of("refuse", "hold"))]
    pub action: String,
    #[validate(max_length(300))]
    pub note: Option<String>,
}

/// Adds a rule and records who did, in one transaction. The unique index settles two staff adding
/// the same rule at once: the second is told it's there.
pub async fn create(staff: &User, form: &RuleForm, request: &Request) -> laravel::Result<i64> {
    let kind = form.kind.as_str();
    let Some(pattern) = normalise(kind, &form.pattern) else {
        match kind {
            "link" => invalid!(pattern => "Enter a site, such as example.com."),
            _ => invalid!(pattern => "Enter a word or a phrase."),
        }
    };
    if pattern.chars().count() > PATTERN_LIMIT {
        invalid!(pattern => "Keep it to 100 characters.");
    }
    let count = db::query!("SELECT count(*) FROM rules")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if count >= RULE_LIMIT {
        invalid!(pattern => "Koma keeps 500 rules at most. Delete one you no longer need first.");
    }

    let (action, staff_id) = (form.action.as_str(), staff.id);
    let note = form
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(str::to_owned);

    db::transaction(async |_| {
        let Some(id) = db::query!(
            "INSERT INTO rules (kind, pattern, action, note, created_by) \
             VALUES ({kind}, {pattern}, {action}, {note}, {staff_id}) \
             ON CONFLICT (kind, pattern) DO NOTHING RETURNING id"
        )
        .scalar::<i64>()
        .await?
        else {
            invalid!(pattern => "There's a rule for that already.");
        };
        audit::record(
            staff,
            "rule.created",
            ("rule", id),
            json!({ "kind": kind, "pattern": pattern, "action": action, "note": note }),
            Some(request),
        )
        .await?;

        Ok(id)
    })
    .await
}

/// Deletes a rule and records who did, in one transaction. False when it was already gone.
/// Whatever it held stays held: the reports keep its words, and a moderator still decides them.
pub async fn delete(staff: &User, id: i64, request: &Request) -> laravel::Result<bool> {
    #[derive(db::FromRow)]
    struct Gone {
        kind: String,
        pattern: String,
        action: String,
    }

    db::transaction(async |_| {
        let Some(gone) = db::query!("DELETE FROM rules WHERE id = {id} RETURNING kind, pattern, action")
            .select_one_as::<Gone>()
            .await?
        else {
            return Ok(false);
        };
        audit::record(
            staff,
            "rule.deleted",
            ("rule", id),
            json!({ "kind": gone.kind, "pattern": gone.pattern, "action": gone.action }),
            Some(request),
        )
        .await?;

        Ok(true)
    })
    .await
}

/// A rule as the rules page lists it.
#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct Listed {
    pub id: i64,
    pub kind: String,
    pub pattern: String,
    pub action: String,
    pub note: Option<String>,
    pub created_by: Option<String>,
    /// UTC, ISO 8601.
    pub created: String,
    /// Everything it has held, and how much of that still waits for a moderator.
    pub holds: i64,
    pub waiting: i64,
}

/// Every rule, by kind and then alphabetically. There are at most `RULE_LIMIT`, so one page holds
/// them all and no cursor is needed.
pub async fn all() -> laravel::Result<Vec<Listed>> {
    let limit = RULE_LIMIT;
    db::query!(
        "SELECT r.id, r.kind, r.pattern, r.action, r.note, u.handle AS created_by, \
                to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created, \
                count(x.id) AS holds, count(x.id) FILTER (WHERE x.status = 'open') AS waiting \
         FROM rules r \
         LEFT JOIN users u ON u.id = r.created_by \
         LEFT JOIN reports x ON x.rule_id = r.id \
         GROUP BY r.id, u.handle \
         ORDER BY array_position(ARRAY['word', 'link', 'spoiler'], r.kind), r.pattern \
         LIMIT {limit}"
    )
    .select_as::<Listed>()
    .await
}

/// A rule's pattern as it's stored and compared: a folded word or phrase, or a bare site.
pub fn normalise(kind: &str, raw: &str) -> Option<String> {
    match kind {
        "link" => host(raw.trim()),
        _ => Some(fold(raw)).filter(|folded| !folded.is_empty()),
    }
}

/// Lower case, full-width letters and digits as ordinary ones, and every run of spaces, tabs and
/// line breaks as one space. What fans write and what rules hold are both compared this way.
/// Characters that change nothing a reader sees in a word: zero-width spaces and joiners, soft
/// hyphens, bidi marks, variation selectors and combining marks.
fn invisible(c: char) -> bool {
    matches!(u32::from(c),
        0x00AD | 0x034F | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F
        | 0xFEFF | 0xFFA0 | 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF
        | 0xFE20..=0xFE2F | 0xE0000..=0xE0FFF)
}

pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars() {
        let c = match u32::from(c) {
            // Full-width ASCII (Ａ, ｂ, ３, ．) is the same letter in a wider box.
            code @ 0xFF01..=0xFF5E => char::from_u32(code - 0xFEE0).unwrap_or(c),
            _ => c,
        };
        // Joiners, variation selectors, combining marks and other invisible characters would let
        // "k\u{200D}ys" slip past a rule, so they're dropped before comparing.
        if invisible(c) {
            continue;
        }
        if c.is_whitespace() {
            if !folded.is_empty() && !folded.ends_with(' ') {
                folded.push(' ');
            }
            continue;
        }
        folded.extend(c.to_lowercase());
    }
    folded.truncate(folded.trim_end().len());

    folded
}

/// Whether `pattern` appears in `text` as a whole word (both already folded). In scripts written
/// without spaces between words, any appearance counts.
pub fn found(text: &str, pattern: &str) -> bool {
    let (Some(first), Some(last)) = (pattern.chars().next(), pattern.chars().next_back()) else {
        return false;
    };

    text.match_indices(pattern).any(|(start, matched)| {
        let before = text[..start].chars().next_back();
        let after = text[start + matched.len()..].chars().next();
        !before.is_some_and(|before| joins(before, first)) && !after.is_some_and(|after| joins(last, after))
    })
}

/// Two letters that would make one word if they sat side by side.
fn joins(a: char, b: char) -> bool {
    a.is_alphanumeric() && b.is_alphanumeric() && !unspaced(a) && !unspaced(b)
}

/// Letters of scripts written without spaces between words: Chinese, Japanese, Korean, Thai, Lao,
/// Khmer and Myanmar. A word there can sit against any other, so it's matched wherever it appears.
fn unspaced(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0E00..=0x0EFF
            | 0x1000..=0x109F
            | 0x1100..=0x11FF
            | 0x1780..=0x17FF
            | 0x2E80..=0x2FDF
            | 0x3040..=0x31FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF66..=0xFF9F
            | 0x20000..=0x3134F
    )
}

/// Every site a text links to or names, without `www.`: from `https://www.Example.com/x?y`,
/// `example.com/x` and `fan@example.com` alike, `example.com`.
pub fn hosts(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '<' | '>'
                        | '"'
                        | '\''
                        | '('
                        | ')'
                        | '['
                        | ']'
                        | '{'
                        | '}'
                        | '|'
                        | '\\'
                        | '^'
                        | '`'
                        | ','
                        | '“'
                        | '”'
                        | '‘'
                        | '’'
                        | '「'
                        | '」'
                        | '『'
                        | '』'
                        | '、'
                        | '。'
                )
        })
        .filter_map(host)
        .collect()
}

/// The site one link or address points at, or `None` when it doesn't look like one: it needs a
/// dot, labels of letters, digits and hyphens, and a top level of at least two letters, so
/// "e.g." and "ep.12" aren't sites.
pub fn host(token: &str) -> Option<String> {
    let token = token.to_lowercase();
    let rest = match token.find("://") {
        Some(at) => &token[at + 3..],
        None => token.as_str(),
    };
    let rest = rest.split(['/', '?', '#']).next()?;
    let rest = rest.rsplit('@').next()?;
    let rest = rest.split(':').next()?;
    let rest = rest.trim_matches(|c: char| !c.is_alphanumeric());
    let rest = rest.strip_prefix("www.").unwrap_or(rest);

    let labels: Vec<&str> = rest.split('.').collect();
    let top = labels.last()?;
    let valid = labels.len() >= 2
        && rest.len() <= 253
        && labels
            .iter()
            .all(|label| !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || c == '-'))
        && top.chars().count() >= 2
        && top.chars().all(char::is_alphabetic);

    valid.then(|| rest.to_owned())
}

/// Whether `host` is the site `site` or somewhere under it.
fn under(host: &str, site: &str) -> bool {
    host == site || host.strip_suffix(site).is_some_and(|rest| rest.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: i64, kind: &str, pattern: &str, action: &str) -> Rule {
        Rule {
            id,
            kind: kind.to_owned(),
            pattern: normalise(kind, pattern).unwrap(),
            action: action.to_owned(),
        }
    }

    #[test]
    fn words_match_whole_words_in_spaced_scripts() {
        assert!(found(&fold("What an ASS move"), "ass"));
        assert!(found(&fold("ass."), "ass"));
        assert!(!found(&fold("a classic episode"), "ass"));
        assert!(!found(&fold("assemble the team"), "ass"));
        assert!(found(&fold("kill   yourself"), &fold("kill yourself")));
        assert!(found(&fold("ＡＳＳ"), "ass"));
        assert!(!found(&fold("anything"), ""));
    }

    #[test]
    fn words_match_anywhere_in_unspaced_scripts() {
        assert!(found(&fold("お前はバカだ"), "バカ"));
        assert!(found(&fold("你是笨蛋吗"), "笨蛋"));
        assert!(found(&fold("너는바보야"), "바보"));
        assert!(found(&fold("lolバカ"), "バカ"));
        assert!(found(&fold("バカlol"), "lol"));
        assert!(found(&fold("مرحبا يا غبي"), "غبي"));
        assert!(!found(&fold("الغبيون"), "غبي"));
    }

    #[test]
    fn sites_are_found_however_they_are_written() {
        assert_eq!(hosts("see https://www.Example.com/x?y=1 now"), vec!["example.com"]);
        assert_eq!(hosts("(example.com/watch)"), vec!["example.com"]);
        assert_eq!(hosts("mail fan@example.com."), vec!["example.com"]);
        assert_eq!(hosts("http://shop.example.com:8080"), vec!["shop.example.com"]);
        assert_eq!(hosts("ｅｘａｍｐｌｅ．ｃｏｍ"), vec!["example.com"]);
        assert!(hosts("e.g. ep.12 3.5 @aki i.e.").is_empty());
        assert!(under("shop.example.com", "example.com"));
        assert!(under("example.com", "example.com"));
        assert!(!under("notexample.com", "example.com"));
        assert_eq!(
            normalise("link", "HTTPS://www.example.com/path"),
            Some("example.com".to_owned())
        );
        assert_eq!(normalise("link", "not a site"), None);
    }

    #[test]
    fn refusals_beat_holds_and_spoilers_need_the_switch_off() {
        let rules = [
            rule(1, "word", "Gojo dies", "hold"),
            rule(2, "spoiler", "Gojo dies", "refuse"),
            rule(3, "link", "example.com", "refuse"),
            rule(4, "word", "freeeps", "hold"),
        ];

        assert_eq!(judge(&rules, "nothing here", false), Judgement::Allow);
        assert!(
            matches!(judge(&rules, "omg GOJO DIES", false), Judgement::Refuse(message) if message.contains("spoiler switch"))
        );
        assert!(matches!(
            judge(&rules, "omg gojo dies", true),
            Judgement::Hold(Hold { rule_id: 1, .. })
        ));
        assert!(
            matches!(judge(&rules, "freeeps at www.example.com", true), Judgement::Refuse(message) if message.contains("example.com"))
        );
        assert!(matches!(
            judge(&rules, "freeeps here", true),
            Judgement::Hold(Hold { rule_id: 4, .. })
        ));
    }

    #[test]
    fn invisible_characters_dont_slip_past() {
        let rules = [rule(1, "word", "kys", "refuse")];
        for text in ["k\u{200D}ys", "k\u{200B}y\u{FE0F}s", "K\u{0301}YS now", "\u{00AD}kys"] {
            assert!(matches!(judge(&rules, text, false), Judgement::Refuse(_)), "{text:?}");
        }
    }
}
