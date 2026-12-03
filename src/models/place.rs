use laravel::model::model;

/// A real place a story is set in, from Wikidata's "narrative location".
#[model]
pub struct Place {
    pub id: i64,
    pub wikidata_id: Option<String>,
    pub name: String,
    pub name_native: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    #[default]
    pub stamps_count: i32,
}
