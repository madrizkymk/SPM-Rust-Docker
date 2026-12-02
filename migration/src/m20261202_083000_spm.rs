use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        add_column(
            m,
            "users",
            "role",
            ColType::StringWithDefault("bidang".to_string()),
        )
        .await?;

        create_table(
            m,
            "pelapors",
            &[
                ("id", ColType::PkAuto),
                ("nama", ColType::String),
                ("no_hp", ColType::String),
                ("alamat", ColType::Text),
            ],
            &[],
        )
        .await?;

        create_table(
            m,
            "pengaduans",
            &[
                ("id", ColType::PkAuto),
                ("pelapor_id", ColType::BigInteger),
                ("no_pengaduan", ColType::StringUniq),
                ("kategori", ColType::String),
                ("judul", ColType::String),
                ("deskripsi", ColType::Text),
                ("foto", ColType::StringNull),
                ("status", ColType::StringWithDefault("dikirim".to_string())),
                ("bidang_id", ColType::BigIntegerNull),
                ("verified_by", ColType::BigIntegerNull),
                ("verified_at", ColType::TimestampWithTimeZoneNull),
                ("catatan_admin", ColType::TextNull),
            ],
            &[
                ("pelapors", ""),
                ("users?", "bidang_id"),
                ("users?", "verified_by"),
            ],
        )
        .await?;

        create_table(
            m,
            "tindak_lanjuts",
            &[
                ("id", ColType::PkAuto),
                ("pengaduan_id", ColType::BigInteger),
                ("user_id", ColType::BigIntegerNull),
                ("catatan", ColType::Text),
                ("status", ColType::StringWithDefault("diproses".to_string())),
            ],
            &[("pengaduans", ""), ("users?", "")],
        )
        .await?;

        create_table(
            m,
            "laporans",
            &[
                ("id", ColType::PkAuto),
                ("pengaduan_id", ColType::BigIntegerNull),
                ("judul", ColType::String),
                ("keterangan", ColType::TextNull),
                ("periode_awal", ColType::DateNull),
                ("periode_akhir", ColType::DateNull),
                ("jumlah_pengaduan", ColType::IntegerNull),
                ("jenis", ColType::StringNull),
            ],
            &[("pengaduans?", "")],
        )
        .await?;

        Ok(())
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "laporans").await?;
        drop_table(m, "tindak_lanjuts").await?;
        drop_table(m, "pengaduans").await?;
        drop_table(m, "pelapors").await?;
        remove_column(m, "users", "role").await?;
        Ok(())
    }
}
