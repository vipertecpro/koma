mod support;

use laravel::testing::prelude::*;
use support::{cast_in, series_with_episodes};

#[laravel::test]
async fn a_series_shows_its_cast_in_billing_order(app: Application) {
    let series = series_with_episodes(2, Some(60)).await;
    let lead = cast_in(&[&series], 0).await;
    let rival = cast_in(&[&series], 1).await;

    app.get(format!("/series/{}", series.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Series/Show")
        .equals("cast.0.slug", lead.slug.as_str())
        .equals("cast.1.slug", rival.slug.as_str());
}

#[laravel::test]
async fn a_character_page_shows_where_they_appear_and_who_with(app: Application) {
    let first = series_with_episodes(1, Some(60)).await;
    let sequel = series_with_episodes(1, Some(60)).await;
    let lead = cast_in(&[&first, &sequel], 0).await;
    let friend = cast_in(&[&first], 1).await;

    app.get(format!("/characters/{}", lead.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Characters/Show")
        .equals("character.name", lead.name.as_str())
        .equals("character.name_native", "竈門炭治郎")
        .equals("character.series_count", 2)
        .equals("appearances.0.slug", first.slug.as_str())
        .equals("appearances.1.slug", sequel.slug.as_str())
        .equals("costars.0.slug", friend.slug.as_str())
        .has_count("costars", 1);

    app.get("/characters/no-such-character").await.assert_not_found();
}
