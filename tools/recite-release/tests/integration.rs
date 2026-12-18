#![cfg(test)]

#[path = "../../../tests/support/shipped_dependencies.rs"]
mod dependency_support;

#[path = "candidates.rs"]
mod candidates;
#[path = "distribution.rs"]
mod distribution;
#[path = "publish_sources.rs"]
mod publish_sources;
#[path = "shipped_dependencies.rs"]
mod shipped_dependencies;
