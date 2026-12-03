//! The bulk seeding engine behind `koma:seed`: deterministic fans, follows, catalogue,
//! bonds, posts and comments, streamed into Postgres with COPY. Seeders in `database/seeders/`
//! take no parameters, so the parameterised engine lives here.

pub mod bonds;
pub mod bulk;
pub mod catalogue;
pub mod comments;
pub mod fans;
// track D: messages
pub mod messages;
mod names;
pub mod posts;
// Track A: hashtags, reactions, saved posts and notifications.
pub mod notifications;
pub mod social;

// Track B (safety): blocks and mutes, then reports, decisions, rules and appeals.
pub mod safety;
// Track C (community)
pub mod community;
