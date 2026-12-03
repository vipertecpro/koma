use laravel::auth::{Auth, Authenticated};
use laravel::head::{self, Head, OgImage};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::comments::{self, Replies};
use crate::actions::posts::{self, PostCard, PostForm, Reader, draft};
use crate::actions::{clubs, pages};
use crate::http::resources::SeriesCard;
use crate::models::{Comment, Post, PostPolicy, Series, User};

#[laravel::query]
pub struct Prefill {
    #[validate(max_length(120))]
    series: Option<String>,
    #[validate(min_value(1), max_value(10000))]
    ep: Option<i32>,
    /// Track C (community): the club to post in.
    #[validate(max_length(60))]
    club: Option<String>,
    /// Track C (community): the page to post as.
    #[validate(max_length(60))]
    page: Option<String>,
}

#[laravel::query]
pub struct Reading {
    /// Uncovers spoilers the reader chose to see: the post's and its comments'.
    #[default]
    show: bool,
    /// "Show older comments": the comments before this one.
    before: Option<i64>,
    /// A thread to read further: its replies after the reply `after`.
    thread: Option<i64>,
    after: Option<i64>,
}

/// The composer, optionally already about a series or episode (the episode page links here).
pub async fn create(Authenticated(user): Authenticated<User>, Query(prefill): Query<Prefill>) -> laravel::Result<Page> {
    // Track C (community): only a member sees "Posting in …"; anyone else gets the plain composer.
    let club = match prefill.club.as_deref() {
        Some(slug) => match clubs::for_posting(&user, Some(slug)).await {
            Ok(Some(club)) => Some(serde_json::json!({ "slug": club.slug, "name": club.name })),
            _ => None,
        },
        None => None,
    };
    let page = match prefill.page.as_deref() {
        Some(slug) => match pages::for_posting(&user, Some(slug)).await {
            Ok(Some(page)) => Some(serde_json::json!({ "slug": page.slug, "name": page.name })),
            _ => None,
        },
        None => None,
    };
    let series = match prefill.series {
        Some(slug) => Series::query().filter(Series::slug.eq(slug)).first().await?,
        None => None,
    };
    let episode = match (&series, prefill.ep) {
        (Some(series), Some(number)) => posts::episode_exists(series.id, number).await?.then_some(number),
        _ => None,
    };

    Ok(inertia::render(
        "Posts/Create",
        props! {
            series => series.as_ref().map(SeriesCard::from),
            episode,
            club,
            page,
            limits => serde_json::json!({ "body": posts::MAX_BODY, "pictures": posts::MAX_PICTURES }),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PostForm>,
) -> laravel::Result<Redirect> {
    // Track C (community): a post in a club goes back to the club, and one as a page to the page.
    let (club, page) = posts_place(&user, &form).await?;
    let back = match (&club, &page) {
        (Some(club), _) => Some(format!("/clubs/{}", club.slug)),
        (_, Some(page)) => Some(format!("/pages/{}", page.slug)),
        _ => None,
    };
    let mut draft = draft(&user, form).await?;
    draft.club = club;
    draft.page = page;
    // Track B (safety): a post the rules hold opens with that said, instead of "Posted.". Only its
    // author can see it, so it opens on its own page rather than in the club or on the page.
    let (status, back) = match draft.hold {
        Some(_) => (crate::actions::rules::HELD_MESSAGE, None),
        None => ("Posted.", back),
    };
    let id = posts::publish(&user, draft).await?;

    Ok(Redirect::to(back.unwrap_or_else(|| format!("/p/{id}"))).with("status", status))
}

/// `/p/{id}`. Anyone may read a post, except a removed one, which only its author still sees.
/// `?show=1` uncovers a spoiler the reader chose to see.
///
/// The comments arrive just after the page, so a shared link opens as fast as before. "Show older
/// comments" appends the next page to `discussion.comments`, matching on id; `thread` is only sent
/// when the page asks for one thread's further replies.
pub async fn show(auth: Auth<User>, Params(id): Params<i64>, Query(reading): Query<Reading>) -> laravel::Result<Page> {
    let viewer = auth.user().await?.map(|viewer| viewer.id);
    let Some(post) = posts::find(id, Reader::Fan(viewer), reading.show).await? else {
        return Err(laravel::abort(404));
    };

    head::merge(preview(&post));

    let (on_post, in_thread) = (post.clone(), post.clone());
    let (before, thread, after) = (reading.before, reading.thread, reading.after);

    Ok(inertia::render(
        "Posts/Show",
        props! {
            post,
            discussion => inertia::defer(async move || comments::on_post(&on_post, viewer, before).await)
                .append_at("comments")
                .match_on("comments.id"),
            thread => inertia::optional(async move || replies(&in_thread, viewer, thread, after).await),
        },
    ))
}

/// A thread under this post, if it is one: a live first comment, not a reply.
async fn replies(
    post: &PostCard,
    viewer: Option<i64>,
    thread: Option<i64>,
    after: Option<i64>,
) -> laravel::Result<Option<Replies>> {
    let Some(thread) = thread else {
        return Ok(None);
    };
    let found = Comment::find(thread).await?;
    let Some(thread) = found.filter(|comment| comment.post_id == post.id && comment.parent_id.is_none()) else {
        return Ok(None);
    };
    if comments::find(thread.id, Reader::Fan(viewer)).await?.is_none() {
        return Ok(None);
    }

    Ok(Some(comments::in_thread(&thread, post, viewer, after).await?))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::delete, &post).await?;
    posts::delete(&post).await?;

    Ok(Redirect::to(format!("/@{}", user.handle)).with("status", "Post deleted."))
}

/// What a shared link shows. A spoiler never reaches a preview, whoever shares it.
fn preview(post: &PostCard) -> Head {
    let about = match (&post.series, post.episode) {
        (Some(series), Some(episode)) => format!(" about {} episode {episode}", series.title),
        (Some(series), None) => format!(" about {}", series.title),
        _ => String::new(),
    };
    // Track C: a page's post is titled with the page, never the fan who wrote it.
    let head = Head::new().title(match &post.page {
        Some(page) => page.name.clone(),
        None => format!("{} (@{})", post.author.name, post.author.handle),
    });

    if post.spoiler || post.covered {
        return head.description(format!("A spoiler{about}. Open it on Koma when you're ready."));
    }

    let text: String = post.body.as_deref().unwrap_or_default().chars().take(160).collect();
    let head = head.description(match text.is_empty() {
        true => format!("A post{about}."),
        false => text,
    });

    match post.pictures.first() {
        Some(picture) => head.og_image(OgImage::new(&picture.url).alt(&picture.alt)),
        None => head,
    }
}

/// Track C (community): the club a post goes in or the page it's written as, checked. Never both.
pub(crate) async fn posts_place(
    user: &User,
    form: &PostForm,
) -> laravel::Result<(Option<posts::InClub>, Option<posts::AsPage>)> {
    let club = clubs::for_posting(user, form.club.as_deref()).await?;
    let page = pages::for_posting(user, form.page.as_deref()).await?;
    if club.is_some() && page.is_some() {
        laravel::validation::invalid!(page => "A post goes in a club or on a page, not both.");
    }

    Ok((club, page))
}
