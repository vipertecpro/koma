use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::validation::invalid;

use crate::actions::avatars::{self, Kind};
use crate::models::{Link, User};

/// The profile form, shared by onboarding and settings.
#[laravel::input]
#[validate(authenticated)]
pub struct ProfileForm {
    #[validate(required, max_length(60))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, regex(r"\A[a-z0-9_.]{3,30}\z"), unique(User::handle, ignore = user))]
    pub handle: String,
    #[validate(max_length(160))]
    pub bio: Option<String>,
    #[validate(max_length(30))]
    pub pronouns: Option<String>,
    /// One link per line, up to four.
    #[validate(max_length(900))]
    pub links: Option<String>,
    #[validate(image, max_kilobytes(8192))]
    pub avatar: Option<UploadedFile>,
    #[validate(image, max_kilobytes(8192))]
    pub cover: Option<UploadedFile>,
    #[serde(default)]
    pub remove_avatar: bool,
    #[serde(default)]
    pub remove_cover: bool,
}

/// Applies the form to the user, replacing photos only when new ones were uploaded.
pub async fn save(user: &mut User, form: ProfileForm) -> laravel::Result<()> {
    let links = parse_links(form.links.as_deref().unwrap_or_default())?;
    let avatar_path = replace_image(
        user.id,
        Kind::Avatar,
        user.avatar_path.clone(),
        form.avatar.as_ref(),
        form.remove_avatar,
    )
    .await?;
    let cover_path = replace_image(
        user.id,
        Kind::Cover,
        user.cover_path.clone(),
        form.cover.as_ref(),
        form.remove_cover,
    )
    .await?;

    update!(user {
        name: form.name.trim(),
        handle: &form.handle,
        bio: form.bio.as_deref().map(str::trim),
        pronouns: form.pronouns.as_deref().map(str::trim),
        links: laravel::db::Json(links),
        avatar_path,
        cover_path,
    })
    .await?;

    Ok(())
}

async fn replace_image(
    user_id: i64,
    kind: Kind,
    current: Option<String>,
    upload: Option<&UploadedFile>,
    remove: bool,
) -> laravel::Result<Option<String>> {
    if upload.is_none() && !remove {
        return Ok(current);
    }

    // The new picture is stored before the old one goes, so a bad upload never leaves a
    // profile pointing at a deleted file.
    let field = kind.field();
    let replacement = match upload {
        Some(file) => match avatars::store(user_id, kind, file).await? {
            Some(path) => Some(path),
            None => {
                invalid!(field.to_string() => "That picture couldn't be read. Use a JPEG, PNG or WebP up to 8,192 pixels on a side.")
            }
        },
        None => None,
    };
    if let Some(old) = current {
        avatars::delete(&old).await?;
    }

    Ok(replacement)
}

fn parse_links(text: &str) -> laravel::Result<Vec<Link>> {
    let urls: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();

    if urls.len() > 4 {
        invalid!(links => "Add up to four links.");
    }

    let mut links = Vec::new();

    for url in urls {
        let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else {
            invalid!(links => format!("{url} needs to start with https://"));
        };

        let host = rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or(rest)
            .trim_start_matches("www.");

        if host.is_empty() || !host.contains('.') || url.len() > 200 {
            invalid!(links => format!("{url} doesn't look like a web address."));
        }

        links.push(Link {
            label: host.to_owned(),
            url: url.to_owned(),
        });
    }

    Ok(links)
}

/// The welcome step's genres. Skipping sends an empty list.
#[laravel::input]
#[validate(authenticated)]
pub struct Interests {
    #[serde(default)]
    #[validate(max_items(12))]
    pub genres: Vec<String>,
}

/// Saves the chosen genres, dropping any Koma doesn't offer, and finishes onboarding.
pub async fn save_interests(user: &mut User, form: Interests) -> laravel::Result<()> {
    let chosen: Vec<String> = form
        .genres
        .into_iter()
        .filter(|genre| crate::support::genres::is_known(genre))
        .collect();

    update!(user {
        favourite_genres: laravel::db::Json(chosen),
        onboarded_at: laravel::now(),
    })
    .await?;

    Ok(())
}
