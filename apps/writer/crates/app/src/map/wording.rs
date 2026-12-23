//! What a map card says of its first passage, on the card and to assistive technology.
use super::*;
use recite_writer_session::map::synopsis::Voice;
use recite_writer_session::map::topology::NodeIndex;

impl crate::Writer {
    /// A card's voice: its first passage's speaker by name, or what kind of passage it is.
    pub fn voice_name<'a>(&'a self, voice: &'a Voice) -> &'a str {
        match voice {
            Voice::Speaker(id) => self.speaker_name(id),
            Voice::Unvoiced => "Dialogue",
            Voice::Reply => "Reply",
            Voice::Empty => "",
        }
    }
    /// What card `index` of `scene` reads as: its title, voice, opening prose and annotations as
    /// separate phrases, so a listener hears where a speaker's name ends and the line begins.
    pub fn card_name(&self, scene: &Scene, index: NodeIndex, title: &str) -> String {
        let synopsis = &scene.projection.synopsis[index.index()];
        [
            title,
            self.voice_name(&synopsis.voice),
            synopsis.prose.as_str(),
        ]
        .into_iter()
        .chain(synopsis.annotations.iter().map(String::as_str))
        .filter(|phrase| !phrase.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
    }
}
