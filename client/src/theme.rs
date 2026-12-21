use ratatui::style::Color;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum Theme {
    #[default]
    Charcoal,
    Paper,
    Mono,
    VsCode,
}

impl Theme {
    pub fn toggle(&mut self) {
        *self = match self {
            Self::Charcoal => Self::Paper,
            Self::Paper => Self::Mono,
            Self::Mono => Self::VsCode,
            Self::VsCode => Self::Charcoal,
        };
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Self::Charcoal => &CHARCOAL,
            Self::Paper => &PAPER,
            Self::Mono => &MONO,
            Self::VsCode => &VS_CODE,
        }
    }
}

pub(crate) struct Palette {
    pub name: &'static str,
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
    pub badge_fg: Color,
    pub badge_bg: Color,
    pub card: Face,
    pub cursor: Face,
    pub selected: Face,
    pub board: Color,
    pub grid: Color,
    pub stone: Color,
}

impl Palette {
    pub fn face(&self, cursor: bool, selected: bool) -> Face {
        if selected {
            self.selected
        } else if cursor {
            self.cursor
        } else {
            self.card
        }
    }
}

// Foregrounds travel with the face, including when selection inverts it.
#[derive(Clone, Copy)]
pub(crate) struct Face {
    pub bg: Color,
    pub ink: Color,
    pub suits: [Color; 3],
}

impl Face {
    pub fn rank(self, red: bool) -> Color {
        if red { self.suits[0] } else { self.ink }
    }

    const fn light(bg: Color) -> Self {
        Self {
            bg,
            ink: INK,
            suits: [rgb(0x76161B), rgb(0x163059), rgb(0x0A402C)],
        }
    }

    const fn mono(ink: Color, bg: Color) -> Self {
        Self {
            bg,
            ink,
            suits: [ink; 3],
        }
    }
}

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const INK: Color = rgb(0x201D1B);
const BLACK: Color = rgb(0x000000);
const WHITE: Color = rgb(0xFFFFFF);

const CHARCOAL: Palette = Palette {
    name: "暖炭灰",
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
    badge_fg: INK,
    badge_bg: rgb(0xDC8263),
    card: Face::light(rgb(0xF5F2E9)),
    cursor: Face::light(rgb(0xFCD5B7)),
    selected: Face::light(rgb(0xF29A74)),
    board: rgb(0xEFCD9B),
    grid: rgb(0x6C4B2B),
    stone: INK,
};

const PAPER: Palette = Palette {
    name: "米白",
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
    card: Face::light(rgb(0xE4DFD3)),
    cursor: Face::light(rgb(0xFFCEAC)),
    selected: Face::light(rgb(0xED946D)),
    ..CHARCOAL
};

const MONO: Palette = Palette {
    name: "纯黑白",
    canvas: BLACK,
    panel: BLACK,
    edge: WHITE,
    text: WHITE,
    muted: WHITE,
    accent: WHITE,
    highlight: BLACK,
    inset: BLACK,
    key: BLACK,
    warning: WHITE,
    warning_bg: BLACK,
    badge_fg: BLACK,
    badge_bg: WHITE,
    card: Face::mono(BLACK, WHITE),
    cursor: Face::mono(BLACK, WHITE),
    selected: Face::mono(WHITE, BLACK),
    board: BLACK,
    grid: WHITE,
    stone: WHITE,
};

const CODE_FACE: Face = Face {
    bg: rgb(0x333333),
    ink: rgb(0xDCDCAA),
    suits: [rgb(0xFFA39B), rgb(0x9CDCFE), rgb(0x4EC9B0)],
};

const VS_CODE: Palette = Palette {
    name: "VS Code",
    canvas: rgb(0x1E1E1E),
    panel: rgb(0x252526),
    edge: rgb(0x656565),
    text: rgb(0xD4D4D4),
    muted: rgb(0xB6B6B6),
    accent: rgb(0x9CDCFE),
    highlight: rgb(0x253D55),
    inset: rgb(0x181818),
    key: rgb(0x3C3C3C),
    warning: rgb(0xFF998A),
    warning_bg: rgb(0x48272B),
    badge_fg: WHITE,
    badge_bg: rgb(0x007ACC),
    card: CODE_FACE,
    cursor: Face {
        bg: rgb(0x094771),
        ..CODE_FACE
    },
    selected: Face::light(rgb(0x9CDCFE)),
    board: rgb(0x252526),
    grid: rgb(0x8A929C),
    stone: rgb(0xF0F0F0),
};
