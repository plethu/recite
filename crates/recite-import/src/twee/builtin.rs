//! The macros that come with SugarCube and Harlowe, and what to do about the ones that Recite has
//! nothing for.

use crate::{MigrationRemedy, guidance::Advice};

pub(super) enum Builtin {
    /// It changes nothing that Recite shows.
    Silent,
    Unsupported(Advice),
}

const AUDIO: &str = "Recite doesn't play sound. Play it in your game, with an effect such as \
                     `! immediate play_sound(\"rain\")`.";
const BACK: &str = "Recite can't go back to the last passage. Write a choice for each passage this \
                    can go to, with a condition for each.";
const FORM: &str = "Recite only has lines and choices. Ask for this in your game, and show the \
                    answer with a placeholder.";
const INCLUDE: &str = "Recite can't show one passage inside another. Copy the passage's lines \
                       here, or jump to it.";
const LOOP: &str = "Recite has no loops. Write each line, or show a list with a placeholder.";
const RANDOM: &str = "Recite never picks at random. Pick in your game, and use a condition to \
                      choose the line.";
const REPLACES: &str = "Recite can't change text that's already on screen. Write the new text as a \
                        line of its own.";
const SCRIPT: &str = "Recite doesn't run scripts. Do this in your game, with an effect.";
const TIMED: &str = "Recite doesn't time its text. To wait, use an effect such as \
                     `! blocking wait(2)`.";

pub(super) fn sugarcube(name: &str) -> Option<Builtin> {
    Some(Builtin::Unsupported(match name {
        "audio" | "cacheaudio" | "createaudiogroup" | "createplaylist" | "masteraudio"
        | "playlist" | "removeaudiogroup" | "removeplaylist" | "waitforaudio" => {
            Advice::with(AUDIO, MigrationRemedy::Media)
        }
        "actions" | "back" | "choice" | "return" => {
            Advice::with(BACK, MigrationRemedy::ComputedLink)
        }
        "checkbox" | "cycle" | "listbox" | "numberbox" | "radiobutton" | "textarea" | "textbox" => {
            Advice::with(FORM, MigrationRemedy::Question)
        }
        "display" | "include" => Advice::with(INCLUDE, MigrationRemedy::Included),
        "break" | "continue" | "for" => LOOP.into(),
        "linkappend" | "linkprepend" | "linkreplace" => {
            Advice::with(REPLACES, MigrationRemedy::Link)
        }
        "append" | "click" | "copy" | "prepend" | "replace" => REPLACES.into(),
        "capture" | "script" | "unset" | "widget" => SCRIPT.into(),
        "next" | "repeat" | "stop" | "timed" | "type" => {
            Advice::with(TIMED, MigrationRemedy::Media)
        }
        "addclass" | "cacheimages" | "css" | "do" | "done" | "redo" | "remove" | "removeclass"
        | "toggleclass" => {
            return Some(Builtin::Silent);
        }
        _ => return None,
    }))
}

/// What a Harlowe macro is for, by its name without `-` or `_`, in lower case.
pub(super) enum HarloweMacro {
    Set,
    Put,
    If,
    Unless,
    ElseIf,
    Else,
    Print,
    GoTo,
    LinkGoTo,
    Link,
    LinkRevealGoTo,
    TextStyle,
    /// Changes how the hook after it looks.
    Looks,
    Unsupported(Advice),
}

pub(super) fn harlowe(name: &str) -> Option<HarloweMacro> {
    const STORES: &str = "Recite can't do this. Do it in your game, with an effect.";
    Some(match name {
        "set" => HarloweMacro::Set,
        "put" | "move" => HarloweMacro::Put,
        "if" => HarloweMacro::If,
        "unless" => HarloweMacro::Unless,
        "elseif" => HarloweMacro::ElseIf,
        "else" => HarloweMacro::Else,
        "print" => HarloweMacro::Print,
        "goto" => HarloweMacro::GoTo,
        "linkgoto" => HarloweMacro::LinkGoTo,
        "link" | "linkreplace" => HarloweMacro::Link,
        "linkrevealgoto" => HarloweMacro::LinkRevealGoTo,
        "textstyle" => HarloweMacro::TextStyle,
        "align" | "background" | "bg" | "border" | "borderradius" | "bordersize" | "button"
        | "charstyle" | "collapse" | "color" | "colour" | "cornerradius" | "css" | "font"
        | "hoverstyle" | "linestyle" | "nobr" | "opacity" | "size" | "t8n" | "t8ndelay"
        | "t8ntime" | "textcolor" | "textcolour" | "textindent" | "textrotate" | "textrotatex"
        | "textrotatey" | "textrotatez" | "textsize" | "transition" | "transitiondelay"
        | "transitiontime" => HarloweMacro::Looks,
        "goback" | "linkback" | "linkundo" | "undo" | "icon-undo" | "restart" => {
            HarloweMacro::Unsupported(Advice::with(BACK, MigrationRemedy::ComputedLink))
        }
        "display" => HarloweMacro::Unsupported(Advice::with(INCLUDE, MigrationRemedy::Included)),
        "for" | "loop" => HarloweMacro::Unsupported(LOOP.into()),
        "either" | "random" | "shuffled" => {
            HarloweMacro::Unsupported(Advice::with(RANDOM, MigrationRemedy::Random))
        }
        "rotated" | "cond" | "nth" | "seq" => HarloweMacro::Unsupported(Advice::calculation(
            "Work out this value in your game and show it with a placeholder.",
        )),
        "after" | "event" | "live" | "stop" | "stoptimer" => {
            HarloweMacro::Unsupported(Advice::with(TIMED, MigrationRemedy::Media))
        }
        "checkbox" | "confirm" | "cyclinglink" | "dialog" | "dropdown" | "forceinput"
        | "inputbox" | "prompt" | "seqlink" | "alert" => {
            HarloweMacro::Unsupported(Advice::with(FORM, MigrationRemedy::Question))
        }
        "append" | "change" | "click" | "clickappend" | "clickgoto" | "clickprepend"
        | "clickreplace" | "enchant" | "hidden" | "hide" | "linkfullscreen" | "more"
        | "mouseout" | "mouseover" | "prepend" | "replace" | "rerun" | "show" => {
            HarloweMacro::Unsupported(REPLACES.into())
        }
        "linkreveal" | "linkrepeat" | "linkrerun" | "linkshow" | "showlink" => {
            HarloweMacro::Unsupported(Advice::with(REPLACES, MigrationRemedy::Link))
        }
        "forget" | "loadgame" | "macro" | "openurl" | "gotourl" | "pagetitle" | "savegame"
        | "script" | "unpack" => HarloweMacro::Unsupported(STORES.into()),
        "a" | "array" | "count" | "datamap" | "dataset" | "dm" | "ds" | "history" | "num"
        | "number" | "round" | "source" | "str" | "string" | "text" => HarloweMacro::Unsupported(
            "Recite can only show a variable here. Work this out in \
                                       your game."
                .into(),
        ),
        _ => return None,
    })
}
