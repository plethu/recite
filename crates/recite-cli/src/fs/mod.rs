mod fixture_scene;
mod here;
mod inputs;
pub(crate) mod output_tree;
mod paths;
mod project;
mod project_asset;
mod project_freshness;
mod project_runs;
mod project_sources;
mod scene_block;
mod schema;
mod sources;
mod write;

#[cfg(test)]
mod tests;

pub(crate) use fixture_scene::{
    fixture_scene, named_scene, warn_keyed_choices, warn_unnamed_scene,
};
pub(crate) use here::{
    paths_or_project_documents, paths_or_project_roots, project_here_or, relative_to,
};
pub(crate) use inputs::{collect_input_files, compile_options, validate_inputs, validate_sources};
pub(crate) use paths::{display_path, reject_output_input_alias, resolve_project_path, same_file};
pub(crate) use project::{check_fresh, validate_project};
pub(crate) use project_freshness::validate_project_asset_freshness;
pub(crate) use project_runs::{Scene, project_fixtures, project_scenes, scenes_of};
pub(crate) use scene_block::start_block;
pub(crate) use schema::{
    load_optional_schema, load_schema, load_schema_for_freshness, warn_schema_choice,
};
pub(crate) use sources::{LooseKeys, SchemaChoice, SourceSet};
pub(crate) use write::{write_new, write_staged, write_staged_asset, write_staged_together};
