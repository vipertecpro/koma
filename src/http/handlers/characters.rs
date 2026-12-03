use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::actions::birthdays;
use crate::actions::characters::{appearances, bonds, costars};
use crate::http::resources::{CharacterDetail, SeriesCard};
use crate::models::{Character, User};

/// A character's page: who they are, where they appear and who with, and what ties fans to them.
pub async fn show(auth: Auth<User>, character: Character) -> laravel::Result<Page> {
    let viewer = auth.user().await?;
    let appearances = appearances(character.id).await?;
    let costars = costars(&character, &appearances).await?;
    let bonds = bonds(&character, viewer.as_ref(), birthdays::today()?).await?;

    Ok(inertia::render(
        "Characters/Show",
        props! {
            character => CharacterDetail::from(&character),
            appearances => appearances.iter().map(SeriesCard::from).collect::<Vec<_>>(),
            costars,
            bonds,
        },
    ))
}
