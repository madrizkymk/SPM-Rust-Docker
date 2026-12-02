use chrono::Local;
use loco_rs::prelude::*;
use sea_orm::{DatabaseBackend, Statement};

pub use super::_entities::pengaduans::{ActiveModel, Entity, Model};
use super::{_entities::pelapors, tindak_lanjuts};

pub const STATUS_DIKIRIM: &str = "dikirim";
pub const STATUS_DIVERIFIKASI: &str = "diverifikasi";
pub const STATUS_DIPROSES: &str = "diproses";
pub const STATUS_SELESAI: &str = "selesai";
pub const STATUS_DITOLAK: &str = "ditolak";

pub const STATUSES: [&str; 5] = [
    STATUS_DIKIRIM,
    STATUS_DIVERIFIKASI,
    STATUS_DIPROSES,
    STATUS_SELESAI,
    STATUS_DITOLAK,
];

pub const CATEGORIES: [&str; 5] = [
    "Sosial dan Lingkungan Hidup",
    "Pendidikan dan Kreativitas",
    "Siaga Bencana",
    "Seni dan Olahraga",
    "Lainnya",
];

pub struct NewComplaint<'a> {
    pub nama: &'a str,
    pub no_hp: &'a str,
    pub alamat: &'a str,
    pub kategori: &'a str,
    pub judul: &'a str,
    pub deskripsi: &'a str,
    pub foto: Option<String>,
}

impl Model {
    pub async fn find_by_number(db: &DatabaseConnection, number: &str) -> ModelResult<Self> {
        Entity::find()
            .filter(
                model::query::condition()
                    .eq(super::_entities::pengaduans::Column::NoPengaduan, number)
                    .build(),
            )
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub async fn create_public(
        db: &DatabaseConnection,
        params: NewComplaint<'_>,
    ) -> ModelResult<Self> {
        let txn = db.begin().await?;
        let today = Local::now().format("%Y%m%d").to_string();
        let prefix = format!("PGN-{today}-");

        let date_key = today
            .parse::<i64>()
            .map_err(|error| ModelError::Any(error.into()))?;
        txn.execute_raw(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT pg_advisory_xact_lock($1)",
            [date_key.into()],
        ))
        .await?;

        let latest = Entity::find()
            .filter(super::_entities::pengaduans::Column::NoPengaduan.like(format!("{prefix}%")))
            .order_by_desc(super::_entities::pengaduans::Column::Id)
            .one(&txn)
            .await?;
        let sequence = latest
            .map(|complaint| {
                complaint
                    .no_pengaduan
                    .strip_prefix(&prefix)
                    .ok_or_else(|| ModelError::msg("invalid complaint number prefix"))?
                    .parse::<u32>()
                    .map_err(|error| ModelError::Any(error.into()))
            })
            .transpose()?
            .map_or(Ok(1), |last| {
                last.checked_add(1)
                    .ok_or_else(|| ModelError::msg("complaint number sequence exhausted"))
            })?;
        let number = format!("{prefix}{sequence:04}");

        let reporter = pelapors::ActiveModel {
            nama: Set(params.nama.to_string()),
            no_hp: Set(params.no_hp.to_string()),
            alamat: Set(params.alamat.to_string()),
            ..Default::default()
        }
        .insert(&txn)
        .await?;
        let complaint = ActiveModel {
            pelapor_id: Set(reporter.id),
            no_pengaduan: Set(number),
            kategori: Set(params.kategori.to_string()),
            judul: Set(params.judul.to_string()),
            deskripsi: Set(params.deskripsi.to_string()),
            foto: Set(params.foto),
            status: Set(STATUS_DIKIRIM.to_string()),
            ..Default::default()
        }
        .insert(&txn)
        .await?;

        txn.commit().await?;
        Ok(complaint)
    }
}

impl ActiveModel {
    pub async fn verify(
        mut self,
        db: &DatabaseConnection,
        bidang_id: i64,
        verified_by: i64,
    ) -> ModelResult<Model> {
        if self.status.as_ref() != STATUS_DIKIRIM {
            return Err(ModelError::msg(
                "complaint can only be verified while it is submitted",
            ));
        }

        self.status = Set(STATUS_DIVERIFIKASI.to_string());
        self.bidang_id = Set(Some(bidang_id));
        self.verified_by = Set(Some(verified_by));
        self.verified_at = Set(Some(Local::now().into()));
        self.catatan_admin = Set(None);
        self.update(db).await.map_err(ModelError::from)
    }

    pub async fn reject(
        mut self,
        db: &DatabaseConnection,
        verified_by: i64,
        note: String,
    ) -> ModelResult<Model> {
        if self.status.as_ref() != STATUS_DIKIRIM {
            return Err(ModelError::msg(
                "complaint can only be rejected while it is submitted",
            ));
        }

        self.status = Set(STATUS_DITOLAK.to_string());
        self.bidang_id = Set(None);
        self.verified_by = Set(Some(verified_by));
        self.verified_at = Set(Some(Local::now().into()));
        self.catatan_admin = Set(Some(note));
        self.update(db).await.map_err(ModelError::from)
    }

    pub async fn add_follow_up(
        db: &DatabaseConnection,
        complaint_id: i64,
        user_id: i64,
        target_status: &str,
        note: String,
    ) -> ModelResult<Model> {
        if !matches!(target_status, STATUS_DIPROSES | STATUS_SELESAI) {
            return Err(ModelError::msg("invalid follow-up status"));
        }

        let txn = db.begin().await?;
        let complaint = Entity::find_by_id(complaint_id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or(ModelError::EntityNotFound)?;

        let allowed = matches!(
            (complaint.status.as_str(), target_status),
            (STATUS_DIVERIFIKASI, STATUS_DIPROSES)
                | (STATUS_DIPROSES, STATUS_DIPROSES)
                | (STATUS_DIPROSES, STATUS_SELESAI)
        );
        if !allowed {
            return Err(ModelError::msg("invalid complaint status transition"));
        }

        tindak_lanjuts::ActiveModel {
            pengaduan_id: Set(complaint_id),
            user_id: Set(Some(user_id)),
            catatan: Set(note),
            status: Set(target_status.to_string()),
            ..Default::default()
        }
        .insert(&txn)
        .await?;

        let mut active = complaint.into_active_model();
        active.status = Set(target_status.to_string());
        let updated = active.update(&txn).await?;
        txn.commit().await?;
        Ok(updated)
    }
}
