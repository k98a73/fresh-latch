use laravel::model::model;

#[model]
pub struct Product {
    pub id: u64,
    pub name: String,
    pub price: i32,
    #[default]
    pub stock: i32,
    pub per_order_limit: i32,
    pub on_sale: bool,
}
