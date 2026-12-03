# The Proof desk: deciding reports in one transaction

[Chapter 16](16-blocking-and-reports.md) ended with reports waiting in a queue. This chapter is
about what staff do with them: open a case, read what was reported, decide, and move on, with the
keyboard if they like. Five things make that safe:

1. **One transaction per decision.** The open reports are locked, the outcome is applied, the
   decision is written, the reports are closed against it and the audit entry is recorded
   together. If any step fails, none of it happened.
2. **The database settles races.** Two moderators deciding the same thing at once can't both
   apply an outcome.
3. **Ranks.** Only staff who outrank the fan a report is about may decide it.
4. **Everyone hears, nobody is named.** Reporters hear the outcome in three words; the fan it was
   about sees the outcome and the reason. Neither learns which moderator decided.
5. **Every route of The Desk that acts records a decision**, not only the Proof desk, so a post
   removed from the posts page answers its reporters too.

The code is in [`src/actions/decisions.rs`](../src/actions/decisions.rs) and
[`src/http/handlers/desk/proofs.rs`](../src/http/handlers/desk/proofs.rs).

## The table

```sql
CREATE TABLE decisions (
    id bigserial PRIMARY KEY,
    target_type text NOT NULL,          -- 'post', 'comment' or 'user', like a report's
    target_id bigint NOT NULL,
    target_user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    outcome text NOT NULL,              -- dismissed, removed, warned, suspended, banned
    reason text NOT NULL,               -- 1 to 500 characters; the fan reads it
    days integer,                       -- only for a suspension, 1 to 365
    decided_by bigint REFERENCES users ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    reversed_at timestamptz,            -- staff undid it: a restore, a lifted suspension or ban
    reversed_by bigint REFERENCES users ON DELETE SET NULL
);
ALTER TABLE reports ADD COLUMN decision_id bigint REFERENCES decisions ON DELETE SET NULL;
```

The checks say what the code also says, so a bug can't write nonsense:
`decisions_days_check` makes `days` present exactly when the outcome is a suspension, and
`decisions_removed_check` refuses "removed" for a profile. `reports_decision_check` keeps an open
report free of a decision.

A decision is never deleted when it's undone. Restoring a post sets `reversed_at` on its removal;
lifting a suspension or a ban does the same for the fan's suspensions or bans. The history keeps
reading true, and an appeal (later in this chapter) has something to point at.

## The case page

`/desk/proofs/{kind}/{id}` shows one reported thing:

- the text as it stands now, which staff see even after a removal, and a post's pictures through
  The Desk's own picture route;
- every open report, oldest first: the reason, the reporter's note, when, and what the reporter
  saw if the text has changed since. Never who sent it;
- the fan's standing, how many open reports name them in all, and their last ten decisions with
  the staff member who made each one;
- the decision form, or the reason it isn't offered.

`{kind}` is a Rust enum, so the router answers `404` for anything that isn't `post`, `comment` or
`user` before a handler runs:

```rust
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Post, Comment, User }

pub async fn show(staff: Authenticated<User>, Params((kind, id)): Params<(Kind, i64)>) -> ...
```

The fan a case is about comes from its newest report, not from the post. That keeps working when
the author deleted the post, and it means an id nobody reported is a 404, so the case page can't
be used to look things up.

## Deciding

```rust
let applied = db::transaction(async |_| {
    let open = db::query!(
        "SELECT id FROM reports WHERE target_type = {target_type} AND target_id = {id} \
         AND status = 'open' ORDER BY id FOR UPDATE"
    )
    .select_as::<i64>()
    .await?;
    if open.is_empty() {
        return Ok(None); // someone else decided first
    }

    // apply: posts::remove, comments::remove, moderation::suspend or moderation::ban
    let (decision, closed) = record(staff, target_type, id, person_id, outcome, reason, days).await?;
    audit::record(staff, "report.decided", (target_type, id), json!({ ... }), Some(request)).await?;

    Ok(Some(taken_down))
})
.await?;
```

`FOR UPDATE` is the race fix. When two moderators decide the same post at the same moment, both
transactions ask for its open reports; Postgres hands the rows to the first and makes the second
wait. When the first commits, the second's `WHERE status = 'open'` is checked again, finds
nothing, and the second moderator is told "Someone else decided this one first." Nothing was
applied twice, and no application-level lock or cache was needed.

Moving a post's pictures off the public disk happens after the transaction commits, because a
file move can't be rolled back. If it fails, the decision still stands and the Desk's existing
"remove again" path finishes the move, as it did before this chapter.

### What each outcome does

| Outcome | Key | Effect | The fan sees | Reporters hear |
|---|---|---|---|---|
| Dismiss | `d` | Closes the reports | Nothing; they were never told about the reports | "No rule broken" |
| Remove | `r` | Takes the post or comment down (its author still sees it, with the reason) | "We removed your post", the reason | "Removed" |
| Warn | `w` | Leaves it up | "A warning about your post", the reason | "Action taken" |
| Suspend | `s` | Signs the fan out everywhere for 1 to 365 days, and takes a reported post or comment down | "Your account was suspended for N days", the reason | "Action taken" |
| Ban | `b` | Signs the fan out until staff lift it, hides their posts, takes a reported post or comment down | "Your account was banned", the reason | "Action taken" |

Reporters never learn which sanction it was: "action taken" covers a warning, a suspension and a
ban, so a report can't be used to find out how someone else's account stands.

The reason is capped at 300 characters because a removal copies it into the post's
`removal_reason`, which holds 300. The form says who reads it: for a dismissal only staff do.

### Ranks

`DeskPolicy::decide_report` allows staff who hold `content.moderate` and outrank the fan, the
same rule as removing a post. Suspend and ban also need `DeskPolicy::moderate`
(`people.moderate`). So:

- a moderator decides about fans, not about another moderator, an admin or the owner;
- nobody decides about their own things ("This is about you, so someone else decides it");
- reports about the owner stay open: nobody outranks them. The queue marks such items "Above
  your rank" instead of hiding them, so they can't be buried quietly. This is an owner decision,
  listed below.

## The rest of The Desk records decisions too

Removing a post or comment from The Desk's posts and comments pages, and suspending or banning
from a person's page, call the same `decisions::record` inside their transactions. A removal made
without opening the Proof desk still closes the reports about that post and tells its author why.
Restoring, lifting a suspension and lifting a ban mark the matching decisions reversed.

The suspension and ban handlers used to write their audit entry after the change, outside a
transaction. They now share `actions/moderation.rs` with the Proof desk and do the change, the
decision and the audit entry in one transaction.

## The keyboard

The queue and the case page answer single keys whenever the focus isn't in a text field, and
both list their keys behind "Keyboard: ?":

| Where | Keys |
|---|---|
| Queue | `j` / `k` next and previous case (the arrows too, once a case has focus); `Enter` or `o` opens it |
| Case | `d` `r` `w` `s` `b` pick an outcome and move to the reason; `Ctrl`+`Enter` (`⌘`+`Enter` on a Mac) decides; `Escape` leaves the field, then `u` or `Escape` goes back |

The card with focus carries the focus ring on its whole outline. Moving between cases scrolls the
card into view, smoothly unless either reduced-motion switch is on (the system setting, or Koma's
own in Settings → Appearance), through `prefersReducedMotion()` from `@koma/ui`. After a
decision the next case this staff member may decide opens on its own; when none is left, the
queue does. The page component is keyed by the case, so the next one always starts with an empty
form: an outcome and reason picked for one case can never carry over to the next. (An early build
missed this; it was caught in the browser, not by a test, because the server can't see it.)

## What the fan and the reporter see

Settings → Safety gains **From the moderators**: each decision about the fan's things, newest
first, thirty at a time with a keyset cursor, with the outcome, the reason, the date, whether it
still stands or was reversed, and a link to the post. **Your reports** now ends each closed
report with "Removed", "Action taken" or "No rule broken".

## The API

| Request | Answer |
|---|---|
| `GET /api/v1/me/decisions?before=` | `{ "data": [{ id, target_type, target_id, outcome, reason, days, decided, reversed, excerpt, link }], "next" }`; dismissals aren't listed |
| `GET /api/v1/me/reports?before=` | as in chapter 16, plus `outcome` (`removed`, `action`, `no_action` or null) and `decided` |

Neither ever includes who decided. The Desk itself has no API: staff work on the website, where
two-step sign-in guards it.

## Limits

Deciding shares The Desk's `throttles::moderation` bucket with removals, suspensions and bans:
60 a minute and 1,000 a day per staff member. Failed attempts count.

## Seeding

After the reports, the moderator account (`moderator@koma.test`) has decided about a third of the
reported posts, a day ago: even ids dismissed, odd ids warned. Nothing is removed, so every seeded
post stays readable for the other tracks' pages and benchmarks. Each decision closes the reports
about its post, so seeded reporters see outcomes and seeded authors see warnings.

## Benchmarks

`proof_case` (`GET /desk/proofs/post/{id}`) joins `proof_desk` in `benchmarks/scenarios.txt`. Both
need a staff sign-in with two-step, which the benchmark harness can't do yet, so both report as
skipped until The Desk's two-step chapter teaches it.

## Edge cases

The answers from [the rulebook's section 3](rulebook.md#3-edge-cases-and-fallbacks) that aren't
obvious from the above:

| Ask | Answer |
|---|---|
| Nothing there yet? | The queue says reports wait there; a case with nothing open shows the latest decision instead of a form; "From the moderators" says what would appear |
| Signed out, suspended, banned? | Guests get the sign-in page; fans get 404, staff without `content.moderate` 403; a suspended or banned staff member is signed out by `account_guard` |
| Author deleted, removed, blocked? | Deleted after reporting: the case keeps every reporter's excerpt and refuses "Remove" (nothing left to remove); warn, suspend and ban still work. Blocks are between fans and don't hide anything from staff at work |
| Two requests at once, or the same one twice? | `FOR UPDATE` on the open reports: the second finds none and is told someone decided first. A double tap is the same case |
| End of a list, or the cursor row deleted? | From the moderators uses `id < before`; the queue is capped at 100 and says how many wait |
| Very long, CJK, right-to-left? | Reasons capped at 300 characters; text renders with `dir="auto"` and keeps line breaks |
| Time zones? | Stored in UTC, sent as ISO 8601, shown in the reader's own zone; a suspension ends `days` × 24 hours after the decision |
| Rate limited? | `429` with `Retry-After`; the website shows the "Too many requests" page |
| Old app, new API? | `outcome` and `decided` were added to `/me/reports`; nothing was renamed |
| An owner decision still pending? | Applied defaults below |
| Reduced motion, screen readers, keyboard? | Every key has a button or link that does the same; outcomes are real radio buttons in a fieldset; the explanation of each is a polite live region |

## Owner decisions (defaults applied)

- **Reports about the owner stay open.** Nobody outranks the owner, so nobody can decide them.
  They stay visible to all staff, marked "Above your rank".
- **Suspending or banning over a post or comment also removes it.** A moderator who wants it left
  up can warn instead, or remove first and suspend from the person's page.
- **Reporters hear "action taken" for warnings, suspensions and bans alike.**
- **The fan never hears about a dismissed report.** They weren't told they were reported.

## Tests

[`tests/decisions.rs`](../tests/decisions.rs):

- Guests, fans, staff without `content.moderate`, suspended staff, an unknown or unreported id
  and a bad kind are each refused on both routes, and a block between staff and author changes
  nothing.
- Removing answers every reporter with "removed", tells the author the reason, writes one
  decision and one audit entry, and nothing returned names the moderator.
- Dismissing and warning leave the post up; the author hears of the warning only.
- Suspending checks its days and signs the fan's phone out; banning over a comment removes it.
- A moderator can't decide a peer's or an admin's, an admin can't decide their own.
- The second of two decisions on one case finds it decided and changes nothing.
- The Desk's removal, restore, suspension and lift record and reverse decisions.
- `/me/decisions` pages by cursor and shows only your own.
- Deciding shares the moderation limit, failures included.
- The outcomes match in the code, the table's check and the case page.

## Rules: refusing or holding before anyone reports

Reports wait for a fan to notice. **Rules** catch the obvious things as they are written: a word or
phrase, a site, or a spoiler keyword, each set to **refuse** or **hold for review**. The code is in
[`src/actions/rules.rs`](../src/actions/rules.rs); staff manage the list at `/desk/rules`.

### The table

`rules` holds `kind` (`word`, `link`, `spoiler`), `pattern`, `action` (`refuse`, `hold`), an
optional staff `note` and who added it. Checks in the table repeat the code's lists and limits
(100 characters a pattern, 300 a note), and a unique index on `(kind, pattern)` means adding the
same rule twice is refused, not stacked: the insert is `ON CONFLICT DO NOTHING RETURNING id`, so two
admins adding it at once get one rule and one "There's a rule for that already."

### Matching

Text is folded first: lower case, full-width letters as ordinary ones, runs of spaces as one.

- **Words** match whole words where a script puts spaces between words, so a rule for "ass" doesn't
  catch "classic". In Chinese, Japanese, Korean, Thai, Lao, Khmer and Myanmar, which don't, they
  match anywhere. Arabic and Hebrew are spaced, so they match as whole words; nothing depends on
  direction.
- **Sites** match the site and everything under it: `example.com` catches `https://www.example.com/x`,
  `shop.example.com` and a bare `example.com/x`, with any user name, port or path stripped. It
  doesn't catch `notexample.com`.
- **Spoiler keywords** match like words, but only when the spoiler switch is off (a comment under a
  spoiler post counts as switched on). Turning it on is all a fan needs to do.

A post's picture descriptions are checked with its text. A refusal beats a hold, so the fan fixes
what they can first; then words, links and spoiler keywords, oldest rule first.

### Refuse or hold

A **refusal** is an ordinary validation error on `body`: nothing is written, and the message names
the word or site so the fan can take it out. A **hold** writes the post or comment already taken
down (`removed_at` set, `removed_by` empty, `held = true`), so every list that hides removed things
hides it with no new filter to forget, and files a report with no reporter (`held = true`,
`rule_id`) in the same transaction. A held post's pictures go to the private disk until it goes up.
The author is told it's waiting for a moderator but never which rule caught it, so nobody can probe
the list for gaps. The author sees a held post on its own page; a held comment is never listed,
even to its author, who is told when they write it (the app gets `removed.held` in the answer).
Held comments don't count towards comment and reply totals until they go up, and nobody is told
about a held post or comment until then: going up (from the Proof desk or a restore on The Desk)
sends what the write held back, once: "commented" to the post's author or "replied" to the
thread's starter, and the mentions. Putting back something staff took down sends nothing again.

On the Proof desk held cases sort straight after urgent ones, with a "Held by a rule" chip.
**Dismiss** or **warn** lets the item up (`held` cleared, `removed_at` cleared, pictures moved to the
public disk); **remove** keeps it down with the moderator's reason. Deleting a rule leaves what it
held waiting.

Rules are checked when posts, comments and replies are **written**. There is no edit route yet;
whichever track adds one must call `rules::check` again.

**Left out on purpose:** matching pictures by hash and spotting reposts. Both need stored
fingerprints and a review of false positives that this chapter doesn't cover.

### Who can do what

Staff who can review content (`content.moderate`) read the list; adding and deleting needs rank 3,
admins and the owner (`DeskPolicy::manage_rules`). Both writes are audited (`rule.created`,
`rule.deleted`) in the same transaction and share the `rules` throttle: 30 a minute and 300 a day.
There's a soft cap of 500 rules, since every post is checked against all of them.

### Seeding and benchmarks

The seed adds seven rules (two words, a site and a spoiler keyword refused; a phrase, a site and a
spoiler keyword held) and one held post with its report. `desk_rules` (`GET /desk/rules`) joins the
Desk scenarios and, like them, reports skipped until the harness can sign in with two-step.

### Edge cases

| Ask | Answer |
|---|---|
| Nothing there yet? | "No rules yet" explains that reports alone bring things in |
| Signed out, fan, suspended? | Guests sign in; fans get 404; staff without `content.moderate` 403; moderators read only; suspended staff are signed out |
| Two requests at once? | The unique index settles duplicate rules; deleting twice is a 404 the second time |
| Very long, CJK, right-to-left? | Patterns over 100 characters are refused; see Matching for scripts; patterns render with `dir="auto"` |
| Outside service down? | None is used |
| Rate limited? | 429 with `Retry-After` |
| Old app, new API? | Only `removed.held` was added; nothing renamed |
| Author is staff or the owner? | Not exempt. The owner's held content can't be decided (nobody outranks them) and stays waiting |

### Owner decisions (defaults applied)

- Moderators read the rules; admins and the owner change them.
- Refusals name the word or site; holds never reveal the rule.
- Held items sort right after urgent ones.
- Held comments are invisible in lists, even to their author.
- Staff aren't exempt; spoiler keywords apply to every series.
- Holds file as "other" (words), "spam" (sites) and "spoiler" (spoiler keywords).
- Deleting a rule leaves its holds open.

### Tests

[`tests/rules.rs`](../tests/rules.rs) covers refusals on the website and the API, spoiler keywords,
held posts and their pictures, removing a held post, held comment counts, deleting a rule, who may
read and change rules (with an id that isn't a rule, a guest, a fan, a suspended admin), the rules
throttle, and that the kinds match in the code, the table and the page. Unit tests in
`src/actions/rules.rs` cover whole words, CJK and Arabic, sites and precedence.
