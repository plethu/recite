//! The macros that come with SugarCube and Harlowe, and what to do about the ones that Recite has
//! nothing for.

pub(super) enum Builtin {
    /// It changes nothing that Recite shows.
    Silent,
    Unsupported(&'static str),
}

const AUDIO: &str =
    "Recite plays no sound. Use an effect instead, such as `! immediate play_sound(\"rain\")`.";
const BACK: &str = "A choice in Recite goes to one block. Link to the passage by its name.";
const FORM: &str = "Recite's dialogue is only lines and choices. Ask for this in your game, and \
                    show the answer with a placeholder.";
const INCLUDE: &str = "Recite can't show one block inside another. Copy the passage's lines here, \
                       or jump to it.";
const LOOP: &str = "Recite has no loops. Write each line, or show a list with a placeholder.";
const RANDOM: &str = "Recite never picks at random. Use a condition to choose, and pick in your \
                      game.";
const REPLACES: &str = "Recite never changes text that's already on screen. Write the new text as \
                        a line of its own.";
const SCRIPT: &str = "Recite runs no scripts. Do this in your game, with an effect.";
const TIMED: &str = "Recite shows text as soon as the player is ready. Use an effect to wait, \
                     such as `! blocking wait(2)`.";

pub(super) fn sugarcube(name: &str) -> Option<Builtin> {
    Some(Builtin::Unsupported(match name {
        "audio" | "cacheaudio" | "createaudiogroup" | "createplaylist" | "masteraudio"
        | "playlist" | "removeaudiogroup" | "removeplaylist" | "waitforaudio" => AUDIO,
        "actions" | "back" | "choice" | "return" => BACK,
        "checkbox" | "cycle" | "listbox" | "numberbox" | "radiobutton" | "textarea" | "textbox" => {
            FORM
        }
        "display" | "include" => INCLUDE,
        "break" | "continue" | "for" => LOOP,
        "append" | "click" | "copy" | "linkappend" | "linkprepend" | "linkreplace" | "prepend"
        | "replace" => REPLACES,
        "capture" | "script" | "unset" | "widget" => SCRIPT,
        "next" | "repeat" | "stop" | "timed" | "type" => TIMED,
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
    Unsupported(&'static str),
}

pub(super) fn harlowe(name: &str) -> Option<HarloweMacro> {
    const STORES: &str = "Recite stores nothing. Do this in your game, with an effect.";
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
            HarloweMacro::Unsupported(BACK)
        }
        "display" => HarloweMacro::Unsupported(INCLUDE),
        "for" | "loop" => HarloweMacro::Unsupported(LOOP),
        "either" | "random" | "shuffled" | "rotated" | "cond" | "nth" | "seq" => {
            HarloweMacro::Unsupported(RANDOM)
        }
        "after" | "event" | "live" | "stop" | "stoptimer" => HarloweMacro::Unsupported(TIMED),
        "checkbox" | "confirm" | "cyclinglink" | "dialog" | "dropdown" | "forceinput"
        | "inputbox" | "prompt" | "seqlink" | "alert" => HarloweMacro::Unsupported(FORM),
        "append" | "change" | "click" | "clickappend" | "clickgoto" | "clickprepend"
        | "clickreplace" | "enchant" | "hidden" | "hide" | "linkfullscreen" | "linkreveal"
        | "linkrepeat" | "linkrerun" | "linkshow" | "more" | "mouseout" | "mouseover"
        | "prepend" | "replace" | "rerun" | "show" | "showlink" => {
            HarloweMacro::Unsupported(REPLACES)
        }
        "forget" | "loadgame" | "macro" | "openurl" | "gotourl" | "pagetitle" | "savegame"
        | "script" | "unpack" => HarloweMacro::Unsupported(STORES),
        "a" | "array" | "count" | "datamap" | "dataset" | "dm" | "ds" | "history" | "num"
        | "number" | "round" | "source" | "str" | "string" | "text" => HarloweMacro::Unsupported(
            "Recite can only show a variable here. Work this out in \
                                       your game.",
        ),
        _ => return None,
    })
}
