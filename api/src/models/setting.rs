use laravel::model::model;

/// `value` es JSON.
#[model]
pub struct Setting {
    #[key]
    pub key: String,
    pub value: String,
}
