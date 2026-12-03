//! The bulk seeding engine behind `koma:seed`: deterministic fans, follows, catalogue,
//! bonds and posts, streamed into Postgres with COPY. Seeders in `database/seeders/`
//! take no parameters, so the parameterised engine lives here.

pub mod bonds;
pub mod bulk;
pub mod catalogue;
pub mod fans;
mod names;
pub mod posts;
