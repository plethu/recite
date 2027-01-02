#![cfg(test)]

#[path = "asset.rs"]
mod asset;
#[path = "catalog_locales.rs"]
mod catalog_locales;
#[path = "catalog_po.rs"]
mod catalog_po;
#[path = "catalog_provenance.rs"]
mod catalog_provenance;
#[path = "drain_limits.rs"]
mod drain_limits;
#[path = "driver.rs"]
mod driver;
#[path = "history_rollback.rs"]
mod history_rollback;
#[path = "reload.rs"]
mod reload;
#[path = "restore_across_patches.rs"]
mod restore_across_patches;
#[path = "scrollback.rs"]
mod scrollback;
#[path = "support/mod.rs"]
mod support;
