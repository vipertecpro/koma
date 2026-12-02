use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::actions::{follows, oshi, pilgrimage};
use crate::http::handlers::characters::spotlights;
use crate::http::resources::Profile;
use crate::models::{Standing, User};

/// `/@handle`. Banned accounts disappear; everyone else, signed in or not, sees the profile.
pub async fn show(auth: Auth<User>, user: User) -> laravel::Result<Page> {
    if user.standing() == Standing::Banned {
        return Err(laravel::abort(404));
    }

    let viewer = auth.user().await?;
    let following = match &viewer {
        Some(viewer) => follows::is_following(viewer.id, user.id).await?,
        None => false,
    };
    let is_self = viewer.as_ref().is_some_and(|viewer| viewer.id == user.id);

    Ok(inertia::render(
        "profiles/Show",
        props! {
            profile => Profile::from(&user),
            oshi => match oshi::of(&user).await? {
                Some(character) => spotlights(&[character]).await?.into_iter().next(),
                None => None,
            },
            stamps => pilgrimage::stamps(user.id).await?,
            following,
            is_self,
        },
    ))
}
