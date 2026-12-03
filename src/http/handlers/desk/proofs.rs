use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::actions::decisions::{self, Decided, DecisionForm, Kind};
use crate::actions::reports;
use crate::models::{DeskPolicy, User};

/// The Proof desk's queue: open reports grouped by what they're about, urgent reasons first.
pub async fn index(Authenticated(staff): Authenticated<User>) -> laravel::Result<Page> {
    staff.authorize(DeskPolicy::view_reports, ()).await?;

    Ok(inertia::render(
        "Desk/Proofs/Index",
        props! {
            queue => reports::queue(&staff).await?,
            waiting => reports::open_count().await?,
            limit => reports::QUEUE_LIMIT,
        },
    ))
}

/// One reported thing: every open report about it (never who sent them), the text as it stands,
/// the fan's history, and the decision form when this staff member may decide.
pub async fn show(
    Authenticated(staff): Authenticated<User>,
    Params((kind, id)): Params<(Kind, i64)>,
) -> laravel::Result<Page> {
    staff.authorize(DeskPolicy::view_reports, ()).await?;

    let Some(case) = decisions::case(&staff, kind, id).await? else {
        return Err(laravel::abort(404));
    };

    Ok(inertia::render(
        "Desk/Proofs/Show",
        props! {
            case => case,
            reason_limit => decisions::REASON_LIMIT,
        },
    ))
}

/// Decides one reported thing, then moves on to the next one this staff member may decide.
pub async fn decide(
    Authenticated(staff): Authenticated<User>,
    Params((kind, id)): Params<(Kind, i64)>,
    request: ValidRequest<DecisionForm>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_reports, ()).await?;

    let Some(person) = decisions::subject(kind, id).await? else {
        return Err(laravel::abort(404));
    };
    staff.authorize(DeskPolicy::decide_report, &person).await?;
    if matches!(request.outcome.as_str(), "suspended" | "banned") {
        staff.authorize(DeskPolicy::moderate, &person).await?;
    }

    let decided = decisions::decide(&staff, kind, id, &person, &request, request.request()).await?;

    Ok(match decided {
        Decided::Already => Redirect::to("/desk/proofs").with("status", "Someone else decided this one first."),
        Decided::Done => match decisions::next_case(&staff).await? {
            Some((target_type, target_id)) => Redirect::to(format!("/desk/proofs/{target_type}/{target_id}"))
                .with("status", "Decided. Here's the next one."),
            None => Redirect::to("/desk/proofs").with("status", "Decided. Nothing else waits for you."),
        },
    })
}
