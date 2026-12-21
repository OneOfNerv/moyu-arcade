use ratatui::style::Color;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum Theme {
    #[default]
    Charcoal,
    Paper,
}

impl Theme {
    pub fn toggle(&mut self) {
        *self = match self {
            Self::Charcoal => Self::Paper,
            Self::Paper => Self::Charcoal,
        };
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Self::Charcoal => &CHARCOAL,
            Self::Paper => &PAPER,
        }
    }
}

pub(crate) struct Palette {
    pub canvas: Color,
    pub panel: Color,
    pub edge: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub highlight: Color,
    pub inset: Color,
    pub key: Color,
    pub warning: Color,
    pub warning_bg: Color,
    pub card: Color,
    pub cursor: Color,
    pub selected: Color,
}

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// Ink and suit colors stay legible on paper, peach and clay card faces.
pub(crate) const INK: Color = rgb(0x201D1B);
pub(crate) const SUIT_RED: Color = rgb(0x76161B);
pub(crate) const CLAY: Color = rgb(0xDC8263);

const CHARCOAL: Palette = Palette {
    canvas: rgb(0x262624),
    panel: rgb(0x30302E),
    edge: rgb(0x6B655D),
    text: rgb(0xFAF9F5),
    muted: rgb(0xBAB5AB),
    accent: rgb(0xF09A79),
    highlight: rgb(0x55382D),
    inset: rgb(0x1E1E1C),
    key: rgb(0x45443F),
    warning: rgb(0xFFABA1),
    warning_bg: rgb(0x482D2B),
    card: rgb(0xF5F2E9),
    cursor: rgb(0xFCD5B7),
    selected: rgb(0xF29A74),
};

const PAPER: Palette = Palette {
    canvas: rgb(0xF5F3EC),
    panel: rgb(0xFFFEFA),
    edge: rgb(0xB5AC9E),
    text: rgb(0x292824),
    muted: rgb(0x686258),
    accent: rgb(0x993F22),
    highlight: rgb(0xF8E1D4),
    inset: rgb(0xF0EDE5),
    key: rgb(0xE5E0D6),
    warning: rgb(0x932723),
    warning_bg: rgb(0xFBE4DF),
    card: rgb(0xE4DFD3),
    cursor: rgb(0xFFCEAC),
    selected: rgb(0xED946D),
};
