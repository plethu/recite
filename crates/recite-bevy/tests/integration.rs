#![cfg(test)]

#[path = "app_roundtrip.rs"]
mod app_roundtrip;
#[path = "conformance.rs"]
mod conformance;
#[path = "native_asset.rs"]
mod native_asset;
#[path = "reactive_harbour.rs"]
mod reactive_harbour;
#[path = "reload.rs"]
#[cfg(debug_assertions)]
mod reload;
#[path = "schema_producer.rs"]
mod schema_producer;
#[path = "sessions.rs"]
mod sessions;
#[path = "typed_calls.rs"]
mod typed_calls;
#[path = "typed_handlers.rs"]
mod typed_handlers;
#[path = "workflow_project.rs"]
mod workflow_project;
