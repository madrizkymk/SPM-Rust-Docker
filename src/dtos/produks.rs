use sea_orm::prelude::DateTimeWithTimeZone;
use ts_rs::TS;

#[derive(serde::Serialize, serde::Deserialize, TS)]
pub struct ProdukDto {
    #[ts(type = "number")]
    pub id: i64,
    pub nama: Option<String>,
    #[ts(type = "number | null")]
    pub harga: Option<i64>,
    #[ts(type = "number | null")]
    pub stok: Option<i64>,
    #[ts(type = "string")]
    pub created_at: DateTimeWithTimeZone,
    #[ts(type = "string")]
    pub updated_at: DateTimeWithTimeZone,
}

impl From<crate::models::_entities::produks::Model> for ProdukDto {
    fn from(m: crate::models::_entities::produks::Model) -> Self {
        Self {
            id: m.id,
            nama: m.nama,
            harga: m.harga,
            stok: m.stok,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, TS)]
pub struct CreateProduk {
    pub nama: Option<String>,
    #[ts(type = "number | null")]
    pub harga: Option<i64>,
    #[ts(type = "number | null")]
    pub stok: Option<i64>,
}

#[derive(serde::Serialize, serde::Deserialize, TS)]
pub struct UpdateProduk {
    pub nama: Option<String>,
    #[ts(type = "number | null")]
    pub harga: Option<i64>,
    #[ts(type = "number | null")]
    pub stok: Option<i64>,
}
