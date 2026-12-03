use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, ProvidesScrollMetadata, ScrollMetadata, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::notifications::{self, Notification};
use crate::models::User;

#[laravel::query]
pub struct Cursor {
    before: Option<i64>,
}

/// One page of notifications for Inertia's infinite scroll.
#[derive(Serialize)]
pub struct NotificationPage {
    data: Vec<Notification>,
    #[serde(skip)]
    before: Option<i64>,
    #[serde(skip)]
    next: Option<i64>,
}

impl ProvidesScrollMetadata for NotificationPage {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors(
            "before",
            None,
            self.next.map(|seq| seq.to_string()),
            self.before.map(|seq| seq.to_string()),
        )
    }
}

/// The fan's notifications. Opening the page doesn't mark them read: the fan does, one by one or
/// all at once, so nothing is lost to a glance.
pub async fn index(Authenticated(fan): Authenticated<User>, Query(cursor): Query<Cursor>) -> laravel::Result<Page> {
    let before = cursor.before;

    Ok(inertia::render(
        "Notifications",
        props! {
            notifications => inertia::scroll_with(async move || -> laravel::Result<NotificationPage> {
                let page = notifications::page(&fan, before).await?;
                Ok(NotificationPage { data: page.notifications, before, next: page.next })
            }),
        },
    ))
}
