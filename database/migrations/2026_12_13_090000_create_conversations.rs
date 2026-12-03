use laravel::db::AnyTransaction;

/// Private messages: one-to-one conversations and small groups. See docs/23-messages.md.
///
/// - `conversations` holds what the whole conversation shares. A direct conversation has a
///   `direct_key` ("lower id:higher id"), so two people only ever have one. A group's `name` is
///   encrypted with the app key, like every message body.
/// - `conversation_members` holds each person's place in it: whether they've accepted, their
///   private read position (`read_message_id`, which drives the unread count) and the shared one
///   (`seen_message_id`, which others see as "Seen" and which stays put while receipts are off or
///   a request is pending). `visible_from` hides what was said before someone joined.
/// - `messages` holds text (encrypted) and small events such as "renamed the group", which carry
///   ids only. `expires_at` is set when a conversation's disappearing timer is on.
///
/// Nobody deletes a membership row: leaving, declining and removal are statuses, so a person can be
/// re-added and staff can see who was in a conversation and when.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE users ADD COLUMN read_receipts boolean NOT NULL DEFAULT true")
        .statement()
        .await?;

    tx.schema()
        .create("conversations", |table| {
            table.id();
            table.string("kind").length(10);
            table.text("name").nullable();
            table.string("direct_key").length(41).nullable();
            table.foreign_id("created_by").nullable().references("users").null_on_delete();
            table.integer("disappear_after").nullable();
            table.integer("members_count").default(0);
            table.integer("messages_count").default(0);
            table.big_integer("last_message_id").nullable();
            table.timestamp("last_message_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("conversation_members", |table| {
            table.foreign_id("conversation_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(10).default("member");
            table.string("status").length(10);
            table.foreign_id("invited_by").nullable().references("users").null_on_delete();
            table.big_integer("visible_from").default(0);
            table.big_integer("read_message_id").default(0);
            table.big_integer("seen_message_id").default(0);
            table.integer("unread_count").default(0);
            table.big_integer("activity_id").default(0);
            table.timestamp("joined_at").use_current();
            table.timestamp("accepted_at").nullable();
            table.timestamp("left_at").nullable();

            table.primary(["conversation_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("messages", |table| {
            table.id();
            table.foreign_id("conversation_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("kind").length(10);
            table.text("body").nullable();
            table.jsonb("event").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamp("created_at").use_current();
        })
        .await?;

    for statement in [
        "ALTER TABLE conversations ADD CONSTRAINT conversations_kind CHECK (kind IN ('direct', 'group'))",
        "ALTER TABLE conversations ADD CONSTRAINT conversations_direct_key \
         CHECK ((kind = 'direct') = (direct_key IS NOT NULL))",
        "ALTER TABLE conversations ADD CONSTRAINT conversations_name CHECK (kind = 'group' OR name IS NULL)",
        "ALTER TABLE conversations ADD CONSTRAINT conversations_disappear_after \
         CHECK (disappear_after IS NULL OR disappear_after IN (86400, 604800))",
        "CREATE UNIQUE INDEX conversations_direct_key_unique ON conversations (direct_key) WHERE direct_key IS NOT NULL",
        // The Desk lists conversations newest first.
        "CREATE INDEX conversations_created_index ON conversations (id DESC)",
        "ALTER TABLE conversation_members ADD CONSTRAINT conversation_members_role CHECK (role IN ('admin', 'member'))",
        "ALTER TABLE conversation_members ADD CONSTRAINT conversation_members_status \
         CHECK (status IN ('active', 'request', 'declined', 'left', 'removed'))",
        // A fan's inbox and requests, most recent activity first: one range per folder.
        "CREATE INDEX conversation_members_inbox_index \
         ON conversation_members (user_id, status, activity_id DESC, conversation_id DESC)",
        // The unread badge on every signed-in page reads only the rows that have something unread.
        "CREATE INDEX conversation_members_unread_index ON conversation_members (user_id) \
         WHERE unread_count > 0 AND status IN ('active', 'request')",
        "CREATE INDEX conversation_members_invited_by_index ON conversation_members (invited_by) \
         WHERE invited_by IS NOT NULL",
        "ALTER TABLE messages ADD CONSTRAINT messages_kind CHECK (kind IN ('text', 'event'))",
        "ALTER TABLE messages ADD CONSTRAINT messages_body CHECK ((kind = 'text') = (body IS NOT NULL))",
        "ALTER TABLE messages ADD CONSTRAINT messages_event CHECK ((kind = 'event') = (event IS NOT NULL))",
        // A conversation's messages, newest first, read a page at a time.
        "CREATE INDEX messages_conversation_index ON messages (conversation_id, id DESC)",
        // The sweep finds what has disappeared without reading anything else.
        "CREATE INDEX messages_expires_index ON messages (expires_at) WHERE expires_at IS NOT NULL",
        // Deleting an account sets its messages' author to null.
        "CREATE INDEX messages_user_index ON messages (user_id) WHERE user_id IS NOT NULL",
        // Track B replaces this with CREATE OR REPLACE VIEW over its reports table, keeping these
        // three columns. Until then nothing is reported, and The Desk shows no message bodies.
        "CREATE VIEW reported_messages AS \
         SELECT NULL::bigint AS message_id, NULL::timestamptz AS first_reported_at, 0::bigint AS reports_count \
         WHERE false",
        "INSERT INTO role_permissions (role_id, permission) \
         SELECT id, permission FROM roles, (VALUES ('conversations.view'), ('messages.read_reported')) AS p(permission) \
         WHERE slug IN ('owner', 'admin', 'moderator') ON CONFLICT DO NOTHING",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
