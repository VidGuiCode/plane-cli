use crossterm::{cursor, execute, style::Print};
use ratatui::{
    backend::{Backend, CrosstermBackend, WindowSize},
    buffer::Cell,
    layout::{Position, Size},
};
use std::{
    env,
    io::{self, Stdout},
};
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Zoom {
    #[default]
    Normal,
    Large,
    Focus,
}

impl Zoom {
    pub fn increase(self) -> Self {
        match self {
            Self::Normal => Self::Large,
            Self::Large | Self::Focus => Self::Focus,
        }
    }

    pub fn decrease(self) -> Self {
        match self {
            Self::Focus => Self::Large,
            Self::Large | Self::Normal => Self::Normal,
        }
    }

    pub fn board_column_width(self) -> u16 {
        match self {
            Self::Normal => 28,
            Self::Large => 44,
            Self::Focus => 64,
        }
    }

    pub fn card_spacing(self) -> u16 {
        match self {
            Self::Normal => 0,
            Self::Large => 1,
            Self::Focus => 2,
        }
    }

    pub fn indicator(self, scaled: bool) -> &'static str {
        match (self, scaled) {
            (Self::Normal, _) => "",
            (Self::Large, false) => "  ·  Large view",
            (Self::Focus, false) => "  ·  Focus view",
            (Self::Large, true) => "  ·  Large view · 200%",
            (Self::Focus, true) => "  ·  Focus view · 200%",
        }
    }
}

/// Ratatui uses logical cells. On a terminal that supports OSC 66, map each
/// cell to a square of physical cells without changing the terminal profile.
pub struct ZoomBackend {
    inner: CrosstermBackend<Stdout>,
    text_sizing: Option<bool>,
    scale: u16,
}

impl ZoomBackend {
    pub fn new() -> Self {
        Self {
            inner: CrosstermBackend::new(io::stdout()),
            text_sizing: None,
            scale: 1,
        }
    }

    pub fn update_zoom(&mut self, zoom: Zoom) -> io::Result<(bool, bool)> {
        let size = self.inner.size()?;
        let large_enough = size.width >= 96 && size.height >= 32;
        let probing = zoom != Zoom::Normal && large_enough && self.text_sizing.is_none();
        let scale = if zoom != Zoom::Normal && large_enough && self.supports_text_sizing()? {
            2
        } else {
            1
        };
        let changed = self.scale != scale;
        self.scale = scale;
        Ok((scale == 2, probing || changed))
    }

    fn supports_text_sizing(&mut self) -> io::Result<bool> {
        if let Some(supported) = self.text_sizing {
            return Ok(supported);
        }
        // Only probe known candidates. A multiplexer or an older terminal can
        // discard OSC 66, in which case the reported cursor stays at column 0.
        let candidate = env::var("TERM").as_deref() == Ok("xterm-kitty")
            || env::var("TERM_PROGRAM").as_deref() == Ok("ghostty");
        if !cfg!(unix)
            || !candidate
            || env::var_os("TMUX").is_some()
            || env::var_os("STY").is_some()
        {
            self.text_sizing = Some(false);
            return Ok(false);
        }
        execute!(
            io::stdout(),
            cursor::MoveTo(0, 0),
            Print("\x1b]66;s=2:w=1; \x1b\\")
        )?;
        let supported = cursor::position().is_ok_and(|(x, y)| x == 2 && y == 0);
        self.text_sizing = Some(supported);
        Ok(supported)
    }

    fn logical(&self, size: Size) -> Size {
        Size::new(size.width / self.scale, size.height / self.scale)
    }
}

impl Backend for ZoomBackend {
    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        if self.scale == 1 {
            return self.inner.draw(content);
        }
        let scaled = content
            .map(|(x, y, cell)| {
                let mut cell = cell.clone();
                let text: String = cell
                    .symbol()
                    .chars()
                    .filter(|ch| !ch.is_control())
                    .collect();
                let width = text.width().clamp(1, 7);
                let text = if text.is_empty() { " " } else { &text };
                cell.set_symbol(&format!("\x1b]66;s={}:w={width};{text}\x1b\\", self.scale));
                (x * self.scale, y * self.scale, cell)
            })
            .collect::<Vec<_>>();
        self.inner
            .draw(scaled.iter().map(|(x, y, cell)| (*x, *y, cell)))
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        self.inner.show_cursor()
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        let position = self.inner.get_cursor_position()?;
        Ok(Position::new(
            position.x / self.scale,
            position.y / self.scale,
        ))
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        let position = position.into();
        self.inner
            .set_cursor_position((position.x * self.scale, position.y * self.scale))
    }

    fn clear(&mut self) -> io::Result<()> {
        self.inner.clear()
    }

    fn size(&self) -> io::Result<Size> {
        Ok(self.logical(self.inner.size()?))
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        let mut size = self.inner.window_size()?;
        size.columns_rows = self.logical(size.columns_rows);
        Ok(size)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
