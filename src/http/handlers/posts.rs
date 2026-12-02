use laravel::auth::{Auth, Authenticated};
use laravel::head::{self, Head, OgImage};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::posts::{self, Draft, PostCard, Reader};
use crate::http::resources::SeriesCard;
use crate::models::{Episode, Post, PostPolicy, Series, User};

/// A post as the composer sends it, on the website and from the app.
#[laravel::input]
#[validate(authenticated)]
pub struct PostForm {
    #[validate(max_length(2000))]
    pub body: Option<String>,
    #[serde(default)]
    #[validate(max_items(4), image, max_kilobytes(10240))]
    pub photos: Vec<UploadedFile>,
    /// A description of each picture, in the same order, for people using screen readers.
    #[serde(default)]
    #[validate(max_items(4), each(max_length(300)))]
    pub alts: Vec<String>,
    #[validate(max_length(120))]
    pub series: Option<String>,
    #[validate(min_value(1), max_value(10000))]
    pub episode: Option<i32>,
    #[serde(default)]
    pub spoiler: bool,
}

#[laravel::query]
pub struct Prefill {
    #[validate(max_length(120))]
    series: Option<String>,
    #[validate(min_value(1), max_value(10000))]
    ep: Option<i32>,
}

#[laravel::query]
pub struct Reveal {
    #[default]
    show: bool,
}

/// The composer, optionally already about a series or episode (the episode page links here).
pub async fn create(
    Authenticated(_user): Authenticated<User>,
    Query(prefill): Query<Prefill>,
) -> laravel::Result<Page> {
    let series = match prefill.series {
        Some(slug) => Series::query().filter(Series::slug.eq(slug)).first().await?,
        None => None,
    };
    let episode = match (&series, prefill.ep) {
        (Some(series), Some(number)) => episode_exists(series.id, number).await?.then_some(number),
        _ => None,
    };

    Ok(inertia::render(
        "posts/Create",
        props! {
            series => series.as_ref().map(SeriesCard::from),
            episode,
            limits => serde_json::json!({ "body": posts::MAX_BODY, "pictures": posts::MAX_PICTURES }),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PostForm>,
) -> laravel::Result<Redirect> {
    let id = posts::publish(&user, draft(form).await?).await?;

    Ok(Redirect::to(format!("/p/{id}")).with("status", "Posted."))
}

/// `/p/{id}`. Anyone may read a post, except a removed one, which only its author still sees.
/// `?show=1` uncovers a spoiler the reader chose to see.
pub async fn show(auth: Auth<User>, Params(id): Params<i64>, Query(reveal): Query<Reveal>) -> laravel::Result<Page> {
    let viewer = auth.user().await?;
    let Some(post) = posts::find(id, Reader::Fan(viewer.as_ref().map(|viewer| viewer.id)), reveal.show).await? else {
        return Err(laravel::abort(404));
    };

    head::merge(preview(&post));

    Ok(inertia::render("posts/Show", props! { post }))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::delete, &post).await?;
    posts::delete(&post).await?;

    Ok(Redirect::to(format!("/@{}", user.handle)).with("status", "Post deleted."))
}

/// Checks the form against the catalogue and turns its pictures into ones safe to keep.
pub async fn draft(form: PostForm) -> laravel::Result<Draft> {
    let body = posts::clean(form.body.as_deref().unwrap_or_default());
    if body.chars().count() > posts::MAX_BODY {
        invalid!(body => "Keep it to 2,000 characters.");
    }
    if body.is_empty() && form.photos.is_empty() {
        invalid!(body => "Write something or add a picture.");
    }

    let slug = form.series.as_deref().map(str::trim).filter(|slug| !slug.is_empty());
    let series = match slug {
        Some(slug) => match Series::query().filter(Series::slug.eq(slug)).first().await? {
            Some(series) => Some(series),
            None => invalid!(series => "That series isn't in the catalogue."),
        },
        None => None,
    };
    let episode_number = match (&series, form.episode) {
        (Some(series), Some(number)) => match episode_exists(series.id, number).await? {
            true => Some(number),
            false => invalid!(episode => format!("{} has no episode {number} yet.", series.title)),
        },
        (None, Some(_)) => invalid!(episode => "Choose the series first."),
        (_, None) => None,
    };

    let mut pictures = Vec::with_capacity(form.photos.len());
    for (index, photo) in form.photos.iter().enumerate() {
        let alt = form.alts.get(index).cloned().unwrap_or_default();
        match posts::prepare(photo.bytes().await?.to_vec(), alt).await? {
            Some(picture) => pictures.push(picture),
            None => invalid!(photos => format!(
                "Picture {} couldn't be read. Use a JPEG, PNG or WebP up to 8,192 pixels on a side.",
                index + 1
            )),
        }
    }

    Ok(Draft {
        body,
        series_id: series.as_ref().map(|series| series.id),
        episode_number,
        spoiler: form.spoiler,
        pictures,
    })
}

async fn episode_exists(series_id: i64, number: i32) -> laravel::Result<bool> {
    Ok(Episode::query()
        .filter(Episode::series_id.eq(series_id))
        .filter(Episode::number.eq(number))
        .first()
        .await?
        .is_some())
}

/// What a shared link shows. A spoiler never reaches a preview, whoever shares it.
fn preview(post: &PostCard) -> Head {
    let about = match (&post.series, post.episode) {
        (Some(series), Some(episode)) => format!(" about {} episode {episode}", series.title),
        (Some(series), None) => format!(" about {}", series.title),
        _ => String::new(),
    };
    let head = Head::new().title(format!("{} (@{})", post.author.name, post.author.handle));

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
