//! Private browser host for the production compiler, runtime and language server.
//!
//! Owns one in-memory scene, its schema and one session. The reader sets the schema's
//! yes-or-no conditions and the scene's text values; effects remain requests, with explicit
//! simulated acknowledgement.
//! The site runs this bridge in terminable Workers, never on the UI thread.

mod game_state;
mod language;
mod output;

use std::collections::BTreeMap;

use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    ChoiceId,
    compiled::{CompiledAssetId, CompiledDialogue, CompilerVersion, SourceMapId},
    schema::SchemaSource,
};
use recite_runtime::{
    DialogueSession, EffectAck, LocaleResolution, acknowledge_effect, choose_with, next_with,
    recheck_prompt_with, start_scene,
};
use wasm_bindgen::prelude::*;

use game_state::GameState;
pub use language::LanguageSession;
use output::BrowserOutput;

// The page's `sizeLimit` in docs-site's playground runner, which refuses larger files first.
const MAX_FILE_BYTES: usize = 64 * 1024;
const SCENE_FILE: &str = "scene.recite";
const SCHEMA_FILE: &str = "schema.toml";

struct ActiveDialogue {
    asset: CompiledDialogue,
    session: DialogueSession,
}

/// One browser-owned dialogue; editing and running starts a fresh session.
#[wasm_bindgen]
#[derive(Default)]
pub struct Playground {
    active: Option<ActiveDialogue>,
    game: GameState,
}

#[wasm_bindgen]
impl Playground {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Compile the scene against the schema and return its first runtime event or diagnostics.
    pub fn run(&mut self, scene: &str, schema: &str) -> Result<String, String> {
        self.active = None;
        if scene.len() > MAX_FILE_BYTES || schema.len() > MAX_FILE_BYTES {
            return Err("This preview accepts files up to 64 KiB each.".to_owned());
        }
        let loaded = SchemaSource::load_str(SCHEMA_FILE, schema);
        let Some(schema) = loaded.source else {
            return output::encode(&BrowserOutput::diagnostics(&loaded.diagnostics)?);
        };
        let schema = schema.schema();
        self.game = GameState::for_schema(schema, std::mem::take(&mut self.game));
        let options = CompileOptions::new(
            CompilerVersion::new(env!("CARGO_PKG_VERSION")).map_err(|error| error.to_string())?,
            CompiledAssetId::new("browser-preview").map_err(|error| error.to_string())?,
            SourceMapId::new("browser-preview-source").map_err(|error| error.to_string())?,
            schema.canonical_fingerprint(),
        );
        let report = CompileRequest::new(
            [CompileInput::new(SCENE_FILE, scene)],
            options,
            Some(schema),
        )
        .asset()
        .map_err(|error| error.to_string())?;
        let Some(asset) = report.asset else {
            return output::encode(&BrowserOutput::diagnostics(&report.diagnostics)?);
        };
        self.game.bind(&asset.dialogue);
        let session = start_scene(&asset.dialogue, None).map_err(|error| error.to_string())?;
        self.active = Some(ActiveDialogue {
            asset: asset.dialogue,
            session,
        });
        self.advance()
    }

    /// Replace the game's condition values: a JSON object from condition name to `true` or
    /// `false`, or to a level for an `…_at_least` condition. A condition left out is `false`, or
    /// level 0.
    pub fn set_conditions(&mut self, conditions: &str) -> Result<(), String> {
        let conditions = serde_json::from_str(conditions).map_err(|error| error.to_string())?;
        self.game.set_conditions(conditions);
        Ok(())
    }

    /// Replace the text the scene's values read as: a JSON object from value name to text.
    /// A value left out reads as empty.
    pub fn fill(&mut self, values: &str) -> Result<(), String> {
        let values: BTreeMap<String, String> =
            serde_json::from_str(values).map_err(|error| error.to_string())?;
        self.game.set_values(values);
        Ok(())
    }

    /// The conditions the last run's schema lets the reader set, as a JSON array of
    /// `{ name, control: "toggle" }` and `{ name, control: "level", stat }`.
    pub fn conditions(&self) -> Result<String, String> {
        serde_json::to_string(&self.game.controls()).map_err(|error| error.to_string())
    }

    /// The text values the last run's scene binds, by name.
    pub fn values(&self) -> Vec<String> {
        self.game.texts()
    }

    /// Advance one event; the runtime owns traversal and its silent-step budget.
    pub fn advance(&mut self) -> Result<String, String> {
        let active = self.active.as_mut().ok_or("Run a scene first.")?;
        let values = LocaleResolution::new().with_values(&self.game);
        let event = next_with(&active.asset, &mut active.session, &self.game, values)
            .map_err(|error| error.to_string())?;
        output::encode(&BrowserOutput::from(event))
    }

    /// Select the stable ID from the currently displayed runtime prompt.
    pub fn select(&mut self, id: &str) -> Result<String, String> {
        let choice = ChoiceId::new(id).map_err(|error| error.to_string())?;
        let active = self.active.as_mut().ok_or("Run a scene first.")?;
        let values = LocaleResolution::new().with_values(&self.game);
        let event = choose_with(
            &active.asset,
            &mut active.session,
            choice,
            &self.game,
            values,
        )
        .map_err(|error| error.to_string())?;
        output::encode(&BrowserOutput::from(event))
    }

    /// Re-check the waiting prompt against the reader's current condition values.
    pub fn recheck(&mut self) -> Result<String, String> {
        let active = self.active.as_mut().ok_or("Run a scene first.")?;
        let values = LocaleResolution::new().with_values(&self.game);
        let event = recheck_prompt_with(&active.asset, &mut active.session, &self.game, values)
            .map_err(|error| error.to_string())?;
        output::encode(&BrowserOutput::from(event))
    }

    /// Simulate completion of the pending blocking request without running an effect.
    pub fn acknowledge(&mut self) -> Result<String, String> {
        let active = self.active.as_mut().ok_or("Run a scene first.")?;
        let id = active
            .session
            .pending_effect()
            .ok_or("No blocking effect is pending.")?
            .id
            .clone();
        acknowledge_effect(&mut active.session, id, EffectAck::Completed)
            .map_err(|error| error.to_string())?;
        self.advance()
    }
}
