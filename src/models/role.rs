use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Role {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub is_system: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

use laravel::auth::{Access, policy};

use crate::models::{Comment, Post, User};
use crate::support::permission::{self, Permission};

/// What staff may do in The Desk. Abilities answer 404 rather than 403 for The Desk itself, so
/// its existence isn't confirmed to anyone without access.
pub struct DeskPolicy;

#[policy]
impl DeskPolicy {
    pub async fn view(user: &User) -> laravel::Result<Access> {
        Ok(match permission::of(user.id).await?.contains(&Permission::DeskView) {
            true => Access::allow(),
            false => Access::deny_as_not_found(),
        })
    }

    pub async fn view_people(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::PeopleView).await
    }

    pub async fn moderate_people(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::PeopleModerate).await
    }

    pub async fn verify_people(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::PeopleVerify).await
    }

    pub async fn manage_roles(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::RolesManage).await
    }

    pub async fn view_audit(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::AuditView).await
    }

    pub async fn edit_catalogue(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::CatalogueEdit).await
    }

    /// Suspending, banning, signing out or resetting two-step for `person`. Only someone who
    /// outranks them may, so nobody can act against their peers, their seniors or themselves.
    pub async fn moderate(user: &User, person: &User) -> laravel::Result<Access> {
        let held = DeskPolicy::holds(user, Permission::PeopleModerate).await?;

        if !held.allowed() {
            return Ok(held);
        }

        Ok(
            match permission::rank(user.id).await? > permission::rank(person.id).await? {
                true => Access::allow(),
                false => Access::deny(format!("@{} holds a role at or above yours.", person.handle)),
            },
        )
    }

    pub async fn view_posts(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::ContentModerate).await
    }

    // Track A: hiding and showing hashtags is content moderation.
    pub async fn moderate_tags(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::ContentModerate).await
    }

    /// Removing a post. Like moderating its author, only someone who outranks them may, so a
    /// moderator can't take down an admin's post or their own.
    pub async fn remove_post(user: &User, post: &Post) -> laravel::Result<Access> {
        let held = DeskPolicy::holds(user, Permission::ContentModerate).await?;

        if !held.allowed() {
            return Ok(held);
        }

        Ok(
            match permission::rank(user.id).await? > permission::rank(post.user_id).await? {
                true => Access::allow(),
                false => Access::deny("The author holds a role at or above yours."),
            },
        )
    }

    /// Removing a comment, on the same terms as a post.
    pub async fn remove_comment(user: &User, comment: &Comment) -> laravel::Result<Access> {
        let held = DeskPolicy::holds(user, Permission::ContentModerate).await?;

        if !held.allowed() {
            return Ok(held);
        }

        Ok(
            match permission::rank(user.id).await? > permission::rank(comment.user_id).await? {
                true => Access::allow(),
                false => Access::deny("The author holds a role at or above yours."),
            },
        )
    }

    /// Restoring a post: on the terms of removing it, and only by its remover or someone at or
    /// above their rank, so a moderator can't overturn what an admin decided.
    pub async fn restore_post(user: &User, post: &Post) -> laravel::Result<Access> {
        let access = DeskPolicy::remove_post(user, post).await?;

        match access.allowed() {
            true => at_or_above_remover(user, post.removed_by).await,
            false => Ok(access),
        }
    }

    /// Restoring a comment, on the same terms as a post.
    pub async fn restore_comment(user: &User, comment: &Comment) -> laravel::Result<Access> {
        let access = DeskPolicy::remove_comment(user, comment).await?;

        match access.allowed() {
            true => at_or_above_remover(user, comment.removed_by).await,
            false => Ok(access),
        }
    }

    /// Changing what a role may do. Owners may change any role but their own, which always keeps
    /// everything; anyone else only the roles below theirs.
    pub async fn edit_role(user: &User, role: &Role) -> laravel::Result<Access> {
        let held = DeskPolicy::holds(user, Permission::RolesManage).await?;

        if !held.allowed() {
            return Ok(held);
        }

        let mine = permission::rank(user.id).await?;

        Ok(
            match mine == permission::OWNER || permission::role_rank(&role.slug) < mine {
                true => Access::allow(),
                false => Access::deny("You can only change roles below your own."),
            },
        )
    }

    /// Giving `person` a role or taking one away. Only an owner may make or unmake an owner;
    /// anyone else may hand out roles below their own, to people below them.
    pub async fn assign_role(user: &User, person: &User, role: &Role) -> laravel::Result<Access> {
        let held = DeskPolicy::holds(user, Permission::RolesManage).await?;

        if !held.allowed() {
            return Ok(held);
        }

        let mine = permission::rank(user.id).await?;

        if mine == permission::OWNER {
            return Ok(Access::allow());
        }

        if role.slug == "owner" {
            return Ok(Access::deny(
                "Only an owner can make someone an owner, or stop them being one.",
            ));
        }

        Ok(
            match permission::role_rank(&role.slug) < mine && permission::rank(person.id).await? < mine {
                true => Access::allow(),
                false => Access::deny("You can only hand out roles below your own, to people below you."),
            },
        )
    }

    // Track B (safety): the Proof desk.

    /// Reading the report queue: the same people who review posts and comments.
    pub async fn view_reports(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::ContentModerate).await
    }

    /// Deciding reports about `person`: staff who review content and outrank them, so nobody
    /// decides about their peers, their seniors or themselves. Suspending and banning also need
    /// `moderate`.
    pub async fn decide_report(user: &User, person: &User) -> laravel::Result<Access> {
        let held = DeskPolicy::holds(user, Permission::ContentModerate).await?;

        if !held.allowed() {
            return Ok(held);
        }
        if user.id == person.id {
            return Ok(Access::deny("This is about you, so someone else decides it."));
        }

        Ok(
            match permission::rank(user.id).await? > permission::rank(person.id).await? {
                true => Access::allow(),
                false => Access::deny(format!("@{} holds a role at or above yours.", person.handle)),
            },
        )
    }

    /// Adding and deleting word, link and spoiler rules: they change what every fan may post, so
    /// it takes content review and an admin's rank or the owner's.
    pub async fn manage_rules(user: &User) -> laravel::Result<Access> {
        let held = DeskPolicy::holds(user, Permission::ContentModerate).await?;

        if !held.allowed() {
            return Ok(held);
        }

        Ok(match permission::rank(user.id).await? >= RULES_RANK {
            true => Access::allow(),
            false => Access::deny("Rules are added and deleted by admins and the owner."),
        })
    }
    // End of track B.
}

/// Track B (safety): the rank that may change Koma's rules, an admin's.
const RULES_RANK: u8 = 3;

impl DeskPolicy {
    async fn holds(user: &User, needed: Permission) -> laravel::Result<Access> {
        Ok(match permission::of(user.id).await?.contains(&needed) {
            true => Access::allow(),
            false => Access::deny(format!("Your role doesn't include \"{}\".", needed.label())),
        })
    }
    /// Acting on a club, page or event from The Desk (track C): staff must outrank whoever runs
    /// it and can't act on one they help run, and lifting a suspension takes someone at or above
    /// whoever placed it, as restoring a post does.
    pub async fn act_on_hosted(user: &User, hosted: &Hosted) -> laravel::Result<Access> {
        if hosted.on_team {
            return Ok(Access::deny(
                "You help run this, so another staff member has to act on it.",
            ));
        }
        if let Some(owner) = hosted.owner
            && permission::rank(user.id).await? <= permission::rank(owner).await?
        {
            return Ok(Access::deny("Whoever runs this holds a role at or above yours."));
        }
        match hosted.lifting {
            true => at_or_above_remover(user, hosted.suspended_by).await,
            false => Ok(Access::allow()),
        }
    }
}

async fn at_or_above_remover(user: &User, removed_by: Option<i64>) -> laravel::Result<Access> {
    let Some(remover) = removed_by.filter(|remover| *remover != user.id) else {
        return Ok(Access::allow());
    };

    Ok(
        match permission::rank(user.id).await? >= permission::rank(remover).await? {
            true => Access::allow(),
            false => Access::deny("Someone above your role removed this, so it's theirs to restore."),
        },
    )
}

/// Who runs a club, page or event, as `DeskPolicy::act_on_hosted` weighs it (track C).
pub struct Hosted {
    pub owner: Option<i64>,
    pub on_team: bool,
    pub suspended_by: Option<i64>,
    pub lifting: bool,
}

impl Hosted {
    /// A club: its owner, and whether `staff_id` is its owner or a moderator.
    pub async fn club(id: i64, staff_id: i64, lifting: bool) -> laravel::Result<Self> {
        let row = laravel::db::query!(
            "SELECT (SELECT user_id FROM club_members WHERE club_id = c.id AND role = 'owner'), \
                    EXISTS (SELECT 1 FROM club_members WHERE club_id = c.id AND user_id = {staff_id} \
                            AND role IN ('owner', 'moderator')), \
                    c.suspended_by \
             FROM clubs c WHERE c.id = {id}"
        )
        .select_one_as::<(Option<i64>, bool, Option<i64>)>()
        .await?;
        Ok(Self::from(row, lifting))
    }

    /// A page: its owner, and whether `staff_id` is any of its managers.
    pub async fn page(id: i64, staff_id: i64, lifting: bool) -> laravel::Result<Self> {
        let row = laravel::db::query!(
            "SELECT (SELECT user_id FROM page_managers WHERE page_id = p.id AND role = 'owner'), \
                    EXISTS (SELECT 1 FROM page_managers WHERE page_id = p.id AND user_id = {staff_id}), \
                    p.suspended_by \
             FROM pages p WHERE p.id = {id}"
        )
        .select_one_as::<(Option<i64>, bool, Option<i64>)>()
        .await?;
        Ok(Self::from(row, lifting))
    }

    /// An event: the fan who made it.
    pub async fn event(id: i64, staff_id: i64, lifting: bool) -> laravel::Result<Self> {
        let row = laravel::db::query!("SELECT user_id, user_id = {staff_id}, suspended_by FROM events WHERE id = {id}")
            .select_one_as::<(Option<i64>, bool, Option<i64>)>()
            .await?;
        Ok(Self::from(row, lifting))
    }

    fn from(row: Option<(Option<i64>, bool, Option<i64>)>, lifting: bool) -> Self {
        let (owner, on_team, suspended_by) = row.unwrap_or((None, false, None));
        Self {
            owner,
            on_team,
            suspended_by,
            lifting,
        }
    }
}
