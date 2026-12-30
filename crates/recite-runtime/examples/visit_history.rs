use std::{
    env,
    error::Error,
    fs::{self, File},
    io::{self, Write as _},
};

use recite_core::compiled::decode_compiled_dialogue_messagepack;
use recite_runtime::DialogueEvent;

#[path = "visit_history/desk.rs"]
mod desk;

use desk::{Desk, DeskHistory};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [asset_path, save_path] = args.as_slice() else {
        return Err(
            io::Error::other("usage: visit_history <asset.recitec> <new-save.json>").into(),
        );
    };
    let asset = decode_compiled_dialogue_messagepack(&fs::read(asset_path)?)?;
    let mut desk = Desk::start(&asset, DeskHistory::default())?;
    let mut choices = [
        "ask_chart",
        "ask_beacon",
        "ask_crossing",
        "return_to_desk",
        "ask_crossing",
        "leave_desk",
    ]
    .into_iter();

    let mut event = desk.next()?;
    loop {
        event = match event {
            DialogueEvent::Line(line) => {
                println!("{}", line.text);
                desk.next()?
            }
            DialogueEvent::Prompt {
                line,
                choices: rows,
            } => {
                if let Some(line) = line {
                    println!("{}", line.text);
                }
                for row in rows {
                    let lock = if row.availability.is_available() {
                        ""
                    } else {
                        " (locked)"
                    };
                    println!("  {}{lock}", row.text);
                }
                let choice = choices
                    .next()
                    .ok_or_else(|| io::Error::other("no scripted choice left"))?;
                println!("> {choice}");
                desk.choose(choice)?
            }
            DialogueEvent::Effect(effect) => {
                if effect.function == "record_desk_visit" && desk.history.visits == 1 {
                    desk.apply_pending()?;
                    File::create_new(save_path)?.write_all(&desk.save()?)?;
                    desk = Desk::restore(&asset, &fs::read(save_path)?)?;
                    let replay = desk.next()?;
                    if replay != DialogueEvent::Effect(effect) {
                        return Err(
                            io::Error::other("expected the saved visit effect to replay").into(),
                        );
                    }
                    println!("Saved and reloaded at the pending visit effect.");
                }
                desk.complete_pending()?;
                desk.next()?
            }
            DialogueEvent::End { .. } => {
                if choices.next().is_some() {
                    return Err(io::Error::other("conversation ended before the script").into());
                }
                println!("Desk visits: {}", desk.history.visits);
                return Ok(());
            }
        };
    }
}
