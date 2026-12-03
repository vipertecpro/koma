//! Private messages: a set the demo account can try every part of messaging with, and a
//! population of conversations between seeded fans for the benchmarks.
//!
//! The demo account gets a long one-to-one conversation (long enough to page back through), a
//! conversation with disappearing messages, a group it runs, a request from someone it doesn't
//! follow, and an invitation to a group it hasn't accepted. The lines include Japanese, Arabic
//! (right to left), emoji and a shout, so every way a message can look is on screen.
//!
//! Like the other seeders, rows are generated in Rust from the seed, sorted by time and numbered,
//! so ids rise with time as they do when people really write. Bodies and group names are
//! encrypted with the app key on the way in, exactly as the app stores them.

use std::collections::HashSet;
use std::fmt::Write as _;

use laravel::crypt;
use laravel::db::{self, sqlx::Postgres};

use super::fans::Rng;
use super::posts::unit;

pub struct Report {
    pub conversations: u64,
    pub groups: u64,
    pub messages: u64,
}

const LINES: &[&str] = &[
    "Did you catch the new episode?",
    "The opening song has been stuck in my head all day.",
    "No spoilers please, I'm two episodes behind!",
    "Okay I finally finished it 😭",
    "That animation in the fight scene though.",
    "Want to start the second season together this weekend?",
    "I made a list of everything we should watch next.",
    "今夜の放送、一緒に見ない？",
    "هل شاهدت الحلقة الأخيرة؟",
    "THAT ENDING!!!",
    "Ha, same.",
    "Honestly the side characters carry this show.",
    "Sending you the clip I was talking about.",
    "I just added it to my watchlist.",
    "Long thought incoming: I think the reason the middle arc works is that it slows down exactly \
     when you expect it to speed up, and lets two characters who never talk finally say what they \
     have been avoiding for twenty episodes. It's the quietest stretch of the show and the one I \
     keep going back to.",
    "Good night! Talk tomorrow.",
];

const GROUP_NAMES: &[&str] = &[
    "Friday watch party",
    "Seiyuu trivia night",
    "Manga club",
    "Spring season picks",
    "Mecha appreciation",
    "Cosplay planning",
    "Studio deep dives",
    "Isekai support group",
];

struct Member {
    user: i64,
    admin: bool,
    /// Still waiting for them to accept.
    request: bool,
    invited_by: Option<i64>,
    /// How many of the newest messages they haven't read.
    unread: usize,
}

struct Conversation {
    group: Option<&'static str>,
    created_by: i64,
    disappear_after: Option<i32>,
    members: Vec<Member>,
}

struct Message {
    conversation: usize,
    user: i64,
    body: Option<&'static str>,
    /// JSON, as the app stores it: ids only.
    event: Option<String>,
    seconds_ago: i64,
}

/// Seeds the demo account's conversations and about one conversation for every eight fans.
pub async fn seed(users: u64, seed: u64) -> laravel::Result<Report> {
    let connection = db::default_connection_for::<Postgres>()?;
    connection
        .query("TRUNCATE conversations, conversation_members, messages RESTART IDENTITY")
        .statement()
        .await?;

    let mut rng = Rng::new(seed ^ 0x3E55_A6E5);
    let mut conversations: Vec<Conversation> = Vec::new();
    let mut messages: Vec<Message> = Vec::new();
    let demo = demo_set(&mut conversations, &mut messages, &mut rng).await?;

    // Everyone else: mostly pairs, one conversation in ten a group.
    let users = users.max(8) as i64;
    let mut pairs: HashSet<(i64, i64)> = demo;
    let target = (users / 8).max(20) as usize;
    let staff = super::fans::STAFF.len() as i64;
    let someone = |rng: &mut Rng| staff + 1 + rng.below((users - staff).max(1) as u64) as i64;
    while conversations.len() < target {
        let index = conversations.len();
        let starter = someone(&mut rng);
        let group = rng.chance(0.1);
        let mut people = vec![starter];
        let size = if group { 3 + rng.below(6) as usize } else { 2 };
        while people.len() < size {
            let person = someone(&mut rng);
            if !people.contains(&person) {
                people.push(person);
            }
        }
        if !group && !pairs.insert((people[0].min(people[1]), people[0].max(people[1]))) {
            continue;
        }

        let reader = rng.below(people.len() as u64) as usize;
        conversations.push(Conversation {
            group: group.then(|| rng.pick(GROUP_NAMES)),
            created_by: starter,
            disappear_after: rng.chance(0.05).then_some(604_800),
            members: people
                .iter()
                .enumerate()
                .map(|(position, &user)| Member {
                    user,
                    admin: group && position == 0,
                    request: false,
                    invited_by: (group && position > 0).then_some(starter),
                    unread: if position == reader { rng.below(3) as usize } else { 0 },
                })
                .collect(),
        });

        // A week-long timer keeps its messages within the last week.
        let span = if conversations[index].disappear_after.is_some() {
            5 * 86_400
        } else {
            60 * 86_400
        };
        let mut at = 3_600 + rng.below(span) as i64;
        if group {
            messages.push(event(index, starter, "{\"type\":\"created\"}", at));
        }
        let count = 1 + (40.0 * unit(&mut rng).powi(3)) as usize;
        for _ in 0..count {
            messages.push(Message {
                conversation: index,
                user: rng.pick(&people),
                body: Some(rng.pick(LINES)),
                event: None,
                seconds_ago: at,
            });
            at = (at - 30 - rng.below(3 * 3_600) as i64).max(60);
        }
    }

    load(&conversations, &messages).await?;

    Ok(Report {
        conversations: conversations.len() as u64,
        groups: conversations
            .iter()
            .filter(|conversation| conversation.group.is_some())
            .count() as u64,
        messages: messages.len() as u64,
    })
}

fn event(conversation: usize, user: i64, event: impl Into<String>, seconds_ago: i64) -> Message {
    Message {
        conversation,
        user,
        body: None,
        event: Some(event.into()),
        seconds_ago,
    }
}

/// The demo account's own conversations. Returns the pairs it already talks with.
async fn demo_set(
    conversations: &mut Vec<Conversation>,
    messages: &mut Vec<Message>,
    rng: &mut Rng,
) -> laravel::Result<HashSet<(i64, i64)>> {
    let handle = super::fans::DEMO_HANDLE;
    let demo = db::query!("SELECT id FROM users WHERE handle = {handle}")
        .scalar::<i64>()
        .await?
        .unwrap_or(1);
    let staff = super::fans::STAFF.len() as i64;
    // Fans the demo account follows, and fans it doesn't (for the request).
    let friends = db::query!(
        "SELECT followee_id FROM follows WHERE follower_id = {demo} AND followee_id > {staff} \
         ORDER BY followee_id LIMIT 8"
    )
    .select_as::<i64>()
    .await?;
    let strangers = db::query!(
        "SELECT id FROM users WHERE id > {staff} AND id <> {demo} AND onboarded_at IS NOT NULL \
         AND id NOT IN (SELECT followee_id FROM follows WHERE follower_id = {demo}) ORDER BY id LIMIT 2"
    )
    .select_as::<i64>()
    .await?;
    if friends.len() < 6 || strangers.len() < 2 {
        // Too few fans to cast the demo's conversations; the population still gets seeded.
        return Ok(HashSet::new());
    }

    let person = |user: i64, unread: usize| Member {
        user,
        admin: false,
        request: false,
        invited_by: None,
        unread,
    };
    let mut pairs = HashSet::new();
    let mut direct =
        |conversations: &mut Vec<Conversation>, other: i64, disappear: Option<i32>, request: bool, unread: usize| {
            pairs.insert((demo.min(other), demo.max(other)));
            conversations.push(Conversation {
                group: None,
                created_by: other,
                disappear_after: disappear,
                members: vec![
                    Member {
                        request,
                        ..person(demo, unread)
                    },
                    person(other, 0),
                ],
            });
            conversations.len() - 1
        };

    // A long conversation to page back through, two of the newest messages unread.
    let long = direct(conversations, friends[0], None, false, 2);
    let mut at = 20 * 86_400;
    for _ in 0..400 {
        let user = if rng.chance(0.5) { demo } else { friends[0] };
        messages.push(Message {
            conversation: long,
            user,
            body: Some(rng.pick(LINES)),
            event: None,
            seconds_ago: at,
        });
        at -= 60 + rng.below(3_600) as i64;
    }
    // The newest two are from the friend, so they are the unread ones.
    for line in ["今夜の放送、一緒に見ない？", "THAT ENDING!!!"] {
        at -= 120;
        messages.push(Message {
            conversation: long,
            user: friends[0],
            body: Some(line),
            event: None,
            seconds_ago: at.max(90),
        });
    }

    // Disappearing after 24 hours: everything within the last few hours.
    let fleeting = direct(conversations, friends[1], Some(86_400), false, 0);
    messages.push(event(
        fleeting,
        demo,
        "{\"type\":\"timer\",\"seconds\":86400}",
        5 * 3_600,
    ));
    for (offset, (user, line)) in [
        (friends[1], "No spoilers please, I'm two episodes behind!"),
        (demo, "Deal. Tell me when you've caught up."),
        (friends[1], "Caught up. Okay I finally finished it 😭"),
    ]
    .into_iter()
    .enumerate()
    {
        messages.push(Message {
            conversation: fleeting,
            user,
            body: Some(line),
            event: None,
            seconds_ago: 4 * 3_600 - offset as i64 * 1_800,
        });
    }

    // A request from someone the demo account doesn't follow.
    let request = direct(conversations, strangers[0], None, true, 2);
    for (offset, line) in [
        "Hi! I loved your post about the spring season.",
        "هل شاهدت الحلقة الأخيرة؟",
    ]
    .into_iter()
    .enumerate()
    {
        messages.push(Message {
            conversation: request,
            user: strangers[0],
            body: Some(line),
            event: None,
            seconds_ago: 2 * 3_600 - offset as i64 * 600,
        });
    }

    // A group the demo account runs.
    let party = conversations.len();
    conversations.push(Conversation {
        group: Some("Friday watch party"),
        created_by: demo,
        disappear_after: None,
        members: std::iter::once(Member {
            admin: true,
            ..person(demo, 1)
        })
        .chain(friends[2..6].iter().map(|&user| Member {
            invited_by: Some(demo),
            ..person(user, 0)
        }))
        .collect(),
    });
    let mut at = 3 * 86_400;
    messages.push(event(party, demo, "{\"type\":\"created\"}", at));
    for _ in 0..40 {
        at -= 300 + rng.below(4 * 3_600) as i64;
        let user = rng.pick(&[demo, friends[2], friends[3], friends[4], friends[5]]);
        messages.push(Message {
            conversation: party,
            user,
            body: Some(rng.pick(LINES)),
            event: None,
            seconds_ago: at.max(300),
        });
    }
    messages.push(Message {
        conversation: party,
        user: friends[3],
        body: Some("Want to start the second season together this weekend?"),
        event: None,
        seconds_ago: 240,
    });

    // An invitation to someone else's group, not yet accepted.
    let trivia = conversations.len();
    conversations.push(Conversation {
        group: Some("Seiyuu trivia night"),
        created_by: strangers[1],
        disappear_after: None,
        members: vec![
            Member {
                admin: true,
                ..person(strangers[1], 0)
            },
            person(friends[6], 0),
            Member {
                request: true,
                invited_by: Some(strangers[1]),
                ..person(demo, 1)
            },
        ],
    });
    messages.push(event(trivia, strangers[1], "{\"type\":\"created\"}", 6 * 3_600));
    messages.push(Message {
        conversation: trivia,
        user: friends[6],
        body: Some("Who voices the narrator? I can never remember."),
        event: None,
        seconds_ago: 5 * 3_600,
    });
    messages.push(event(
        trivia,
        strangers[1],
        format!("{{\"type\":\"added\",\"target\":{demo}}}"),
        4 * 3_600,
    ));
    messages.push(Message {
        conversation: trivia,
        user: strangers[1],
        body: Some("Adding a few more people, one sec."),
        event: None,
        seconds_ago: 3_000,
    });

    Ok(pairs)
}

/// Encrypts, numbers and streams everything in, then works out the counts the app keeps.
async fn load(conversations: &[Conversation], messages: &[Message]) -> laravel::Result<()> {
    // Oldest first; the sort is stable, so a group's "created" stays ahead of its first message.
    let mut order: Vec<usize> = (0..messages.len()).collect();
    order.sort_by_key(|&index| std::cmp::Reverse(messages[index].seconds_ago));
    let mut ids = vec![0i64; messages.len()];
    for (position, &index) in order.iter().enumerate() {
        ids[index] = position as i64 + 1;
    }
    // Each conversation's message ids, oldest first, for read positions.
    let mut by_conversation: Vec<Vec<i64>> = vec![Vec::new(); conversations.len()];
    for &index in &order {
        by_conversation[messages[index].conversation].push(ids[index]);
    }

    let connection = db::default_connection_for::<Postgres>()?;
    let mut native = connection.acquire().await?;
    for statement in [
        "CREATE TEMP TABLE seeded_conversations (id bigint, kind text, name text, direct_key text, \
         created_by bigint, disappear_after int, seconds_ago bigint) ON COMMIT PRESERVE ROWS",
        "CREATE TEMP TABLE seeded_members (conversation_id bigint, user_id bigint, role text, status text, \
         invited_by bigint, read_message_id bigint) ON COMMIT PRESERVE ROWS",
        "CREATE TEMP TABLE seeded_messages (id bigint, conversation_id bigint, user_id bigint, kind text, \
         body text, event text, seconds_ago bigint) ON COMMIT PRESERVE ROWS",
    ] {
        db::sqlx::query(db::sqlx::AssertSqlSafe(statement))
            .execute(&mut *native)
            .await?;
    }

    let null = || "\\N".to_owned();
    let mut rows = String::with_capacity(1 << 20);
    let mut members = String::with_capacity(1 << 20);
    for (index, conversation) in conversations.iter().enumerate() {
        let id = index as i64 + 1;
        let first = order
            .iter()
            .find(|&&message| messages[message].conversation == index)
            .map_or(3_600, |&message| messages[message].seconds_ago + 60);
        let direct_key = match conversation.group {
            None => {
                let (a, b) = (conversation.members[0].user, conversation.members[1].user);
                format!("{}:{}", a.min(b), a.max(b))
            }
            Some(_) => null(),
        };
        let name = conversation
            .group
            .map_or_else(null, |name| crypt::encrypt_string(name).unwrap_or_else(|_| null()));
        let _ = writeln!(
            rows,
            "{id}\t{}\t{name}\t{direct_key}\t{}\t{}\t{first}",
            if conversation.group.is_some() {
                "group"
            } else {
                "direct"
            },
            conversation.created_by,
            conversation
                .disappear_after
                .map_or_else(null, |seconds| seconds.to_string()),
        );
        let ids = &by_conversation[index];
        for member in &conversation.members {
            let read = ids
                .len()
                .checked_sub(member.unread + 1)
                .map_or(0, |position| ids[position]);
            let _ = writeln!(
                members,
                "{id}\t{}\t{}\t{}\t{}\t{read}",
                member.user,
                if member.admin { "admin" } else { "member" },
                if member.request { "request" } else { "active" },
                member.invited_by.map_or_else(null, |user| user.to_string()),
            );
        }
    }
    for (statement, data) in [
        ("COPY seeded_conversations FROM STDIN", &rows),
        ("COPY seeded_members FROM STDIN", &members),
    ] {
        let mut copy = native.copy_in_raw(statement).await?;
        copy.send(data.as_bytes()).await?;
        copy.finish().await?;
    }

    let mut copy = native.copy_in_raw("COPY seeded_messages FROM STDIN").await?;
    let mut rows = String::with_capacity(8 << 20);
    for &index in &order {
        let message = &messages[index];
        let body = message
            .body
            .map_or_else(null, |body| crypt::encrypt_string(body).unwrap_or_else(|_| null()));
        let _ = writeln!(
            rows,
            "{}\t{}\t{}\t{}\t{body}\t{}\t{}",
            ids[index],
            message.conversation + 1,
            message.user,
            if message.body.is_some() { "text" } else { "event" },
            message.event.as_deref().map_or_else(null, str::to_owned),
            message.seconds_ago,
        );
        if rows.len() > 8 << 20 {
            copy.send(rows.as_bytes()).await?;
            rows.clear();
        }
    }
    copy.send(rows.as_bytes()).await?;
    copy.finish().await?;

    for statement in [
        "INSERT INTO conversations (id, kind, name, direct_key, created_by, disappear_after, created_at, updated_at) \
         SELECT id, kind, name, direct_key, created_by, disappear_after, \
                now() - make_interval(secs => seconds_ago), now() - make_interval(secs => seconds_ago) \
         FROM seeded_conversations ORDER BY id",
        "INSERT INTO messages (id, conversation_id, user_id, kind, body, event, expires_at, created_at) \
         SELECT s.id, s.conversation_id, s.user_id, s.kind, s.body, s.event::jsonb, \
                CASE WHEN s.kind = 'text' THEN now() - make_interval(secs => s.seconds_ago) \
                     + make_interval(secs => c.disappear_after) END, \
                now() - make_interval(secs => s.seconds_ago) \
         FROM seeded_messages s JOIN seeded_conversations c ON c.id = s.conversation_id ORDER BY s.id",
        "INSERT INTO conversation_members (conversation_id, user_id, role, status, invited_by, read_message_id, \
             seen_message_id, joined_at, accepted_at) \
         SELECT m.conversation_id, m.user_id, m.role, m.status, m.invited_by, m.read_message_id, \
                CASE WHEN m.status = 'active' THEN m.read_message_id ELSE 0 END, \
                now() - make_interval(secs => c.seconds_ago), \
                CASE WHEN m.status = 'active' THEN now() - make_interval(secs => c.seconds_ago) END \
         FROM seeded_members m JOIN seeded_conversations c ON c.id = m.conversation_id",
        "DROP TABLE seeded_conversations, seeded_members, seeded_messages",
        "SELECT setval(pg_get_serial_sequence('conversations', 'id'), greatest((SELECT max(id) FROM conversations), 1))",
        "SELECT setval(pg_get_serial_sequence('messages', 'id'), greatest((SELECT max(id) FROM messages), 1))",
        // The counts the app keeps as people write, worked out once for everything.
        "UPDATE conversations c SET members_count = s.members, messages_count = s.messages, \
             last_message_id = s.last_id, last_message_at = s.last_at, updated_at = coalesce(s.last_at, c.updated_at) \
         FROM (SELECT c2.id, \
                      (SELECT count(*) FROM conversation_members m WHERE m.conversation_id = c2.id AND m.status IN ('active', 'request')) AS members, \
                      count(msg.id) AS messages, max(msg.id) AS last_id, max(msg.created_at) AS last_at \
               FROM conversations c2 LEFT JOIN messages msg ON msg.conversation_id = c2.id GROUP BY c2.id) s \
         WHERE c.id = s.id",
        "UPDATE conversation_members m SET activity_id = coalesce(c.last_message_id, 0), \
             unread_count = (SELECT count(*) FROM messages msg WHERE msg.conversation_id = m.conversation_id \
                 AND msg.id > m.read_message_id AND msg.kind = 'text' AND msg.user_id IS DISTINCT FROM m.user_id) \
         FROM conversations c WHERE c.id = m.conversation_id",
        // A group invitation is one unread at its own place, and shows what's said from it on.
        "UPDATE conversation_members m SET visible_from = e.id - 1, read_message_id = e.id - 1, \
             activity_id = e.id, unread_count = 1 \
         FROM conversations c, (SELECT msg.conversation_id, (msg.event->>'target')::bigint AS target, \
                 max(msg.id) AS id FROM messages msg \
             WHERE msg.kind = 'event' AND msg.event->>'type' = 'added' GROUP BY 1, 2) e \
         WHERE c.id = m.conversation_id AND c.kind = 'group' AND m.status = 'request' \
             AND e.conversation_id = m.conversation_id AND e.target = m.user_id",
        // Someone waiting on a one-to-one request has spent one of their three for each message.
        "UPDATE conversation_members m SET waiting_sent = (SELECT count(*) FROM messages msg \
             WHERE msg.conversation_id = m.conversation_id AND msg.user_id = m.user_id AND msg.kind = 'text') \
         FROM conversations c WHERE c.id = m.conversation_id AND c.kind = 'direct' AND m.status = 'active' \
         AND EXISTS (SELECT 1 FROM conversation_members o WHERE o.conversation_id = m.conversation_id \
             AND o.user_id <> m.user_id AND o.status <> 'active')",
    ] {
        db::sqlx::query(db::sqlx::AssertSqlSafe(statement))
            .execute(&mut *native)
            .await?;
    }

    Ok(())
}
