// track F: API parity
pub mod accounts;
pub mod browser_sessions;

pub mod airing;
pub mod audit;
pub mod avatars;
pub mod birthdays;
pub mod browse;
pub mod characters;
pub mod comments;
pub mod discovery;
pub mod fan_cards;
pub mod feed; // track A
pub mod follows;
pub mod oshi;
pub mod pilgrimage;
pub mod post_pictures;
pub mod posts;
pub mod profiles;
pub mod sign_in;
pub mod spoilers;
pub mod tokens;
pub mod two_factor;
pub mod verification;
pub mod watchlist;
// track D: messages
pub mod conversation_desk;
pub mod messages;
// Track A: reactions, saved posts, hashtags, mentions, notifications, search, explore and previews.
pub mod explore;
pub mod hashtags;
pub mod mentions;
pub mod notifications;
pub mod previews;
pub mod reactions;
pub mod saved_posts;
pub mod search;

// Track B (safety): blocking and muting, reports, the proof desk, rules and appeals.
pub mod blocks;
pub mod decisions;
pub mod moderation;
pub mod reports;
pub mod rules;
// Track C (community)
pub mod clubs;
pub mod events;
pub mod friends;
pub mod pages;
