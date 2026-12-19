//! The OFL type families Recite's tools embed, so their text looks the same without system fonts.
//! Each family's licence is `OFL.txt` in its folder under `fonts/`.

/// One embedded font file and the family name it registers under.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub family: &'static str,
    pub data: &'static [u8],
}

macro_rules! face {
    ($family:literal, $path:literal) => {
        Face {
            family: $family,
            data: include_bytes!(concat!("../fonts/", $path)),
        }
    };
}

pub const FRAUNCES_DISPLAY: Face = face!(
    "Fraunces 72pt Soft",
    "fraunces/Fraunces72ptSoft-SemiBold.ttf"
);
pub const FRAUNCES: Face = face!("Fraunces", "fraunces/Fraunces-Variable.ttf");
pub const LITERATA: Face = face!("Literata", "literata/Literata-Variable.ttf");
pub const LITERATA_ITALIC: Face = face!("Literata", "literata/Literata-Italic-Variable.ttf");
pub const IBM_PLEX_SANS: Face = face!("IBM Plex Sans", "ibm-plex-sans/IBMPlexSans-Regular.ttf");
pub const IBM_PLEX_SANS_ITALIC: Face =
    face!("IBM Plex Sans", "ibm-plex-sans/IBMPlexSans-Italic.ttf");
pub const IBM_PLEX_SANS_MEDIUM: Face =
    face!("IBM Plex Sans", "ibm-plex-sans/IBMPlexSans-Medium.ttf");
pub const IBM_PLEX_SANS_MEDIUM_ITALIC: Face = face!(
    "IBM Plex Sans",
    "ibm-plex-sans/IBMPlexSans-MediumItalic.ttf"
);
pub const IBM_PLEX_SANS_SEMIBOLD: Face =
    face!("IBM Plex Sans", "ibm-plex-sans/IBMPlexSans-SemiBold.ttf");
pub const IBM_PLEX_MONO: Face = face!("IBM Plex Mono", "ibm-plex-mono/IBMPlexMono-Regular.ttf");
pub const IBM_PLEX_MONO_ITALIC: Face =
    face!("IBM Plex Mono", "ibm-plex-mono/IBMPlexMono-Italic.ttf");
pub const IBM_PLEX_MONO_MEDIUM: Face =
    face!("IBM Plex Mono", "ibm-plex-mono/IBMPlexMono-Medium.ttf");

/// Every face, for a tool that registers the whole inventory.
pub const ALL: &[Face] = &[
    FRAUNCES_DISPLAY,
    FRAUNCES,
    LITERATA,
    LITERATA_ITALIC,
    IBM_PLEX_SANS,
    IBM_PLEX_SANS_ITALIC,
    IBM_PLEX_SANS_MEDIUM,
    IBM_PLEX_SANS_MEDIUM_ITALIC,
    IBM_PLEX_SANS_SEMIBOLD,
    IBM_PLEX_MONO,
    IBM_PLEX_MONO_ITALIC,
    IBM_PLEX_MONO_MEDIUM,
];
