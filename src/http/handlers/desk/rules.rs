//! The Desk's rules page: the words, sites and spoiler keywords Koma refuses or holds. Staff who
//! review content read them; admins and the owner add and delete them. See actions/rules.rs.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::rules::{self, RuleForm};
use crate::models::{DeskPolicy, User};

pub async fn index(Authenticated(staff): Authenticated<User>) -> laravel::Result<Page> {
    staff.authorize(DeskPolicy::view_reports, ()).await?;
    let manage = DeskPolicy::manage_rules(&staff).await?;

    Ok(inertia::render(
        "Desk/Rules/Index",
        props! {
            rules => rules::all().await?,
            can_manage => manage.allowed(),
            limits => json!({ "rules": rules::RULE_LIMIT, "pattern": rules::PATTERN_LIMIT, "note": 300 }),
        },
    ))
}

pub async fn store(
    Authenticated(staff): Authenticated<User>,
    request: ValidRequest<RuleForm>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_reports, ()).await?;
    staff.authorize(DeskPolicy::manage_rules, ()).await?;
    rules::create(&staff, &request, request.request()).await?;

    Ok(Redirect::to("/desk/rules").with("status", "Rule added. It applies to everything written from now on."))
}

pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_reports, ()).await?;
    staff.authorize(DeskPolicy::manage_rules, ()).await?;
    if !rules::delete(&staff, id, &request).await? {
        return Err(laravel::abort(404));
    }

    Ok(Redirect::to("/desk/rules").with(
        "status",
        "Rule deleted. Anything it held still waits on the Proof desk.",
    ))
}
