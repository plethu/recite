use std::{num::NonZeroU64, path::Path};

use bevy_app::App;
use bevy_asset::{AssetPlugin, Assets, Handle};
use bevy_ecs::message::{MessageCursor, Messages};
use recite_bevy::{
    ReciteChoiceAccepted, ReciteDialogueAsset, ReciteOutput, ReciteOutputValue, RecitePlugin,
    ReciteRequest, ReciteRestore, ReciteStart,
    scrollback::{
        HistoryBranchId, Occurrence, Presentation, Retention, Scrollback, ScrollbackSave,
    },
    unhandled_calls,
};
use recite_core::{ChoiceId, LineId, LocaleId, compiled::CompiledAssetId};
use recite_runtime::DialogueEvent;

use super::{
    Result,
    game::{self, Game, PendingAck},
    project,
    screen::{Line, Screen},
};

pub(super) struct Save {
    session: Vec<u8>,
    game_and_screen: Vec<u8>,
    history: Vec<u8>,
}

const RETENTION: Retention = Retention::Latest { max_entries: 64 };

pub(super) struct Harbour {
    pub(super) app: App,
    pub(super) history: Scrollback,
    asset_id: CompiledAssetId,
    // This counter belongs to the running host, outside all three save payloads.
    branch: NonZeroU64,
    asset: Handle<ReciteDialogueAsset>,
    block: String,
    outputs: MessageCursor<ReciteOutput>,
    screen: Screen,
}

impl Harbour {
    pub(super) fn new(root: &Path) -> Result<Self> {
        let mut app = App::new();
        app.add_plugins((AssetPlugin::default(), RecitePlugin))
            .add_message::<ReciteChoiceAccepted>();
        game::install(&mut app);
        let (dialogue, block) = project::load(&mut app, root)?;
        assert_eq!(unhandled_calls(app.world(), &dialogue), []);
        let asset_id = dialogue.dialogue().dialogue().header.asset_id.clone();
        let asset = app
            .world_mut()
            .resource_mut::<Assets<ReciteDialogueAsset>>()
            .add(dialogue);
        app.update();
        Ok(Self {
            app,
            history: Scrollback::new(HistoryBranchId::new(NonZeroU64::MIN), RETENTION),
            asset_id,
            branch: NonZeroU64::MIN,
            asset,
            block,
            outputs: MessageCursor::default(),
            screen: Screen::default(),
        })
    }

    fn output(&mut self) -> Result<ReciteOutput> {
        self.app.update();
        let mut unread = self
            .outputs
            .read(self.app.world().resource::<Messages<ReciteOutput>>());
        let output = unread.next().ok_or("missing request output")?;
        assert!(unread.next().is_none());
        Ok(output.clone())
    }

    fn request(&mut self, request: ReciteRequest) -> Result<ReciteOutput> {
        self.app.world_mut().write_message(request);
        self.output()
    }

    pub(super) fn start(&mut self, locale: Option<&str>) -> Result<()> {
        self.screen = Screen::default();
        self.screen.locale = locale.map(str::to_owned);
        let mut start = ReciteStart::new(self.asset.clone());
        start.block_id = Some(self.block.clone());
        start.locale = locale.map(LocaleId::new).transpose()?;
        let events = self.request_dialogue(ReciteRequest::Start(start))?;
        self.receive(events)
    }

    fn request_dialogue(&mut self, request: ReciteRequest) -> Result<Vec<DialogueEvent>> {
        dialogue(self.request(request)?.value)
    }

    fn receive(&mut self, events: Vec<DialogueEvent>) -> Result<()> {
        let locale = self
            .screen
            .locale
            .as_deref()
            .map(LocaleId::new)
            .transpose()?;
        let game = self.app.world().resource::<Game>();
        self.screen
            .enqueue(events, locale.as_ref(), &game.keeper_name);
        Ok(())
    }

    pub(super) fn show_next(&mut self) -> Result<Option<(Line, Presentation, Occurrence)>> {
        let Some(line) = self.screen.advance() else {
            return Ok(None);
        };
        let slot = self.history.presentation();
        let handle = self.confirm(&line, slot)?;
        Ok(Some((line, slot, handle)))
    }

    pub(super) fn confirm(&mut self, line: &Line, slot: Presentation) -> Result<Occurrence> {
        Ok(self.history.record_line(
            slot,
            self.asset_id.clone(),
            LineId::new(&line.id)?,
            line.displayed.clone(),
        )?)
    }

    pub(super) fn show_to_prompt(&mut self) -> Result<()> {
        while self.show_next()?.is_some() {}
        Ok(())
    }

    pub(super) fn row_available(&self, id: &str) -> Option<bool> {
        self.screen.row_available(id)
    }

    pub(super) fn choose(&mut self, id: &str) -> Result<Option<Occurrence>> {
        let response = self
            .screen
            .response(id)
            .ok_or("choice was never shown")?
            .clone();
        let output = self.request(ReciteRequest::SelectChoiceForScrollback(ChoiceId::new(id)?))?;
        let accepted = self
            .app
            .world_mut()
            .resource_mut::<Messages<ReciteChoiceAccepted>>()
            .drain()
            .collect::<Vec<_>>();
        if let ReciteOutputValue::Error { error, .. } = output.value {
            assert!(accepted.is_empty());
            assert_eq!(
                error.kind(),
                recite_bevy::AdapterErrorKind::UnavailableChoice
            );
            return Ok(None);
        }
        let [proof]: [_; 1] = accepted
            .try_into()
            .map_err(|_| "expected one accepted response")?;
        assert_eq!(proof.session, None);
        assert_eq!(proof.sequence, output.sequence);
        // The displayed row is the response in this host. A UI echo would share this confirmation.
        println!("> {}", response.text);
        let handle = self.history.record_choice(
            self.history.presentation(),
            proof.accepted,
            None,
            response,
        )?;
        self.screen.clear_prompt();
        self.receive(dialogue(output.value)?)?;
        Ok(Some(handle))
    }

    pub(super) fn acknowledge(&mut self) -> Result<()> {
        let ack = self
            .app
            .world_mut()
            .resource_mut::<PendingAck>()
            .0
            .take()
            .ok_or("no pending effect")?;
        ack.complete(&mut self.app.world_mut().commands());
        self.app.world_mut().flush();
        let events = dialogue(self.output()?.value)?;
        self.app.world_mut().resource_mut::<Game>().clear_receipt();
        self.receive(events)
    }

    pub(super) fn snapshot(&mut self) -> Result<Vec<u8>> {
        match self.request(ReciteRequest::Snapshot)?.value {
            ReciteOutputValue::Snapshot(bytes) => Ok(bytes),
            other => Err(format!("expected snapshot, got {other:?}").into()),
        }
    }

    pub(super) fn save(&mut self) -> Result<Save> {
        Ok(Save {
            session: self.snapshot()?,
            game_and_screen: serde_json::to_vec(&(
                self.app.world().resource::<Game>(),
                &self.screen,
            ))?,
            history: serde_json::to_vec(&self.history.save())?,
        })
    }

    pub(super) fn end(&mut self) -> Result<()> {
        assert!(matches!(
            self.request(ReciteRequest::End)?.value,
            ReciteOutputValue::Ended
        ));
        Ok(())
    }

    pub(super) fn restore(&mut self, save: Save) -> Result<()> {
        let (game, screen): (Game, Screen) = serde_json::from_slice(&save.game_and_screen)?;
        self.branch = self
            .branch
            .checked_add(1)
            .ok_or("history branches exhausted")?;
        let history = serde_json::from_slice::<ScrollbackSave>(&save.history)?
            .open(HistoryBranchId::new(self.branch), RETENTION)?;
        self.end()?;
        self.app
            .insert_resource(game)
            .insert_resource(PendingAck::default());
        let resumed = self.request(ReciteRequest::Restore(ReciteRestore::new(
            self.asset.clone(),
            save.session,
        )))?;
        assert!(matches!(resumed.value, ReciteOutputValue::Resumed { .. }));
        // The restored prompt describes the active runtime position. The screen save
        // owns which of its lead-in lines actually reached the player.
        self.screen = screen;
        self.history = history;
        Ok(())
    }

    pub(super) fn ended(&self) -> bool {
        self.screen.ended()
    }
}

fn dialogue(output: ReciteOutputValue) -> Result<Vec<DialogueEvent>> {
    match output {
        ReciteOutputValue::Dialogue(events) => Ok(events),
        other => Err(format!("expected dialogue, got {other:?}").into()),
    }
}
