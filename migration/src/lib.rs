#![allow(elided_lifetimes_in_paths)]
#![allow(clippy::wildcard_imports)]
pub use sea_orm_migration::prelude::*;
mod m20220101_000001_users;

mod m20261201_144958_produks;
mod m20261202_083000_spm;
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20220101_000001_users::Migration),
            Box::new(m20261201_144958_produks::Migration),
            Box::new(m20261202_083000_spm::Migration),
            // inject-above (do not remove this comment)
        ]
    }
}
