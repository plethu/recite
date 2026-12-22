#![cfg(test)]

#[path = "app_roundtrip.rs"]
mod app_roundtrip;
#[path = "conformance.rs"]
mod conformance;
#[path = "native_asset.rs"]
mod native_asset;
#[path = "reload.rs"]
#[cfg(debug_assertions)]
mod reload;
#[path = "schema_producer.rs"]
mod schema_producer;
#[path = "sessions.rs"]
mod sessions;
#[path = "workflow_project.rs"]
mod workflow_project;
