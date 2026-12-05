// Solidtime TUI palettes, adapted from VidGuiCode's MIT-licensed theme.rs.
use ratatui::style::{Color, Style};

const THEMES: &[(&str, [u32; 8])] = &[
    (
        "Plane",
        [
            0x121416, 0x191b1d, 0x183246, 0x3e454c, 0xf0f2f4, 0xa2abb4, 0x66c6ff, 0x22262b,
        ],
    ),
    (
        "Default",
        [
            0x0f0f14, 0x1a1a22, 0x2c2645, 0x3d3b48, 0xeeedf5, 0x9e9cad, 0xc2acff, 0x2b2c39,
        ],
    ),
    (
        "Graphite",
        [
            0x141618, 0x1f2123, 0x363a3e, 0x494e53, 0xeef0f2, 0xa2aab1, 0xcdd6dd, 0x2f3337,
        ],
    ),
    (
        "Yaru",
        [
            0x191518, 0x252024, 0x472b2f, 0x5e4f57, 0xf6ece8, 0xbaaaae, 0xff8a60, 0x392b2f,
        ],
    ),
    (
        "Discord",
        [
            0x16181f, 0x21232c, 0x333a64, 0x404561, 0xeff1ff, 0xa6adc5, 0x919eff, 0x2d3247,
        ],
    ),
    (
        "Spotify",
        [
            0x0c0c0c, 0x121212, 0x193926, 0x39413c, 0xf2f4f2, 0xaeb6b0, 0x1ed760, 0x1f2e25,
        ],
    ),
    (
        "Crimson",
        [
            0x000000, 0x000000, 0x340c12, 0x482026, 0xf5f1f2, 0xa49397, 0xff4551, 0x1c0d10,
        ],
    ),
    (
        "Midnight",
        [
            0x101923, 0x162433, 0x254459, 0x425e72, 0xe8f4fb, 0xa4becf, 0x83d9fa, 0x213648,
        ],
    ),
    (
        "Evergreen",
        [
            0x121b17, 0x192720, 0x304737, 0x496252, 0xe9f2e5, 0xb1c4b5, 0xd1e797, 0x293a2e,
        ],
    ),
    (
        "Ember",
        [
            0x1e1714, 0x2b211c, 0x4e3428, 0x735343, 0xfff0e5, 0xd4b9a8, 0xffac7b, 0x3b2c25,
        ],
    ),
    (
        "Paper",
        [
            0xe9edf1, 0xfafcfe, 0xdce8fa, 0x8897ad, 0x182638, 0x4e5d71, 0x234b9e, 0xd3dce9,
        ],
    ),
    (
        "Porcelain",
        [
            0xeeeaf4, 0xfdfaff, 0xece1f8, 0x9d8bad, 0x2e223b, 0x61516d, 0x65389d, 0xe3d7ed,
        ],
    ),
    (
        "Sandstone",
        [
            0xf0e7d8, 0xfffaf0, 0xf1deca, 0xa7917a, 0x37281f, 0x645346, 0x8b3a27, 0xe6d7c2,
        ],
    ),
    (
        "Matcha",
        [
            0xe8eee0, 0xf8fbf3, 0xdfead2, 0x8b9b7e, 0x263327, 0x4e604b, 0x365a2c, 0xdbe5d3,
        ],
    ),
];

#[derive(Clone, Copy, Default)]
pub struct Theme(pub usize);

impl Theme {
    pub fn parse(name: &str) -> Option<Self> {
        THEMES
            .iter()
            .position(|(label, _)| label.eq_ignore_ascii_case(name.trim()))
            .map(Self)
    }

    pub fn name(self) -> &'static str {
        THEMES[self.0].0
    }

    pub fn names() -> impl Iterator<Item = &'static str> {
        THEMES.iter().map(|(name, _)| *name)
    }

    pub fn palette(self) -> Palette {
        let [background, surface, highlight, border, text, muted, accent, track] = THEMES[self.0]
            .1
            .map(|hex| Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8));
        Palette {
            background,
            surface,
            highlight,
            border,
            text,
            muted,
            accent,
            track,
            in_progress: if matches!(self.name(), "Paper" | "Porcelain" | "Sandstone" | "Matcha") {
                Color::Rgb(135, 80, 20)
            } else {
                Color::Rgb(246, 185, 87)
            },
            completed: if matches!(self.name(), "Paper" | "Porcelain" | "Sandstone" | "Matcha") {
                Color::Rgb(32, 99, 68)
            } else {
                Color::Rgb(108, 205, 143)
            },
        }
    }
}

pub struct Palette {
    pub background: Color,
    pub surface: Color,
    pub highlight: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub track: Color,
    pub in_progress: Color,
    pub completed: Color,
}

impl Palette {
    pub fn base(&self) -> Style {
        Style::new().fg(self.text).bg(self.background)
    }
}
