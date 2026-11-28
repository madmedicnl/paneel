//! Colour palettes and the few styles every panel shares.
//!
//! A theme is a flat list of colours, the way lazymark's is: a base for the
//! screen, a surface for panels and selection, and an accent per role. Every
//! panel draws from here so a change of theme changes the whole screen.

use ratatui::style::{Color, Modifier, Style};

/// A full palette. `Copy` because the app passes it into every draw call.
#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub base: Color,
    pub mantle: Color,
    pub surface: Color,
    pub overlay: Color,
    pub text: Color,
    pub subtext: Color,
    pub accent: Color,
    pub accent2: Color,
    pub green: Color,
    pub yellow: Color,
    pub red: Color,
    pub peach: Color,
    pub teal: Color,
    pub blue: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

/// The themes offered in the settings and on the command line.
pub const THEMES: &[(&str, &str)] = &[
    ("terminal", "Terminal (volgt je thema)"),
    ("kugelwagen", "Kugelwagen"),
    ("catppuccin-mocha", "Catppuccin Mocha"),
    ("catppuccin-macchiato", "Catppuccin Macchiato"),
    ("catppuccin-frappe", "Catppuccin Frappé"),
    ("tokyo-night", "Tokyo Night"),
    ("gruvbox", "Gruvbox"),
    ("nord", "Nord"),
    ("dracula", "Dracula"),
    ("one-dark", "One Dark"),
    ("everforest", "Everforest"),
    ("solarized-light", "Solarized Light"),
];

impl Theme {
    pub fn border(&self, focused: bool) -> Style {
        if focused {
            Style::default().fg(self.accent)
        } else {
            Style::default().fg(self.surface)
        }
    }

    pub fn title(&self, focused: bool) -> Style {
        // The blocks announce themselves in the alarm colour; focus is on the
        // border, so a title does not have to change hue to say where you are.
        let style = Style::default().fg(self.red);
        if focused {
            style.add_modifier(Modifier::BOLD)
        } else {
            style
        }
    }

    pub fn selected(&self) -> Style {
        if self.follows_terminal() {
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::default()
                .bg(self.surface)
                .fg(self.text)
                .add_modifier(Modifier::BOLD)
        }
    }

    /// The background of a selected row: reverse video when the palette is
    /// the terminal's own, the palette's surface otherwise.
    pub fn selection_fill(&self) -> Style {
        if self.follows_terminal() {
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default().bg(self.surface)
        }
    }

    /// A span inside a selected row. The terminal theme paints the whole row
    /// in reverse and drops the semantic colour there, so a green checkbox or
    /// a red date never lands on a background that makes it unreadable.
    pub fn select(&self, style: Style) -> Style {
        if self.follows_terminal() {
            self.selected()
        } else {
            style.patch(self.selection_fill())
        }
    }

    /// The active tab in the key bar.
    pub fn active_tab(&self) -> Style {
        if self.follows_terminal() {
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::default()
                .bg(self.accent)
                .fg(self.base)
                .add_modifier(Modifier::BOLD)
        }
    }

    fn follows_terminal(&self) -> bool {
        self.name == "terminal"
    }

    pub fn text_style(&self) -> Style {
        Style::default().fg(self.text)
    }

    pub fn muted(&self) -> Style {
        Style::default().fg(self.subtext)
    }

    pub fn faint(&self) -> Style {
        Style::default().fg(self.overlay)
    }

    pub fn accent(&self) -> Style {
        Style::default().fg(self.accent)
    }

    pub fn key(&self) -> Style {
        Style::default()
            .bg(self.surface)
            .fg(self.text)
            .add_modifier(Modifier::BOLD)
    }

    pub fn status(&self) -> Style {
        Style::default().fg(self.overlay)
    }
}

fn terminal_theme() -> Theme {
    Theme {
        name: "terminal",
        base: Color::Reset,
        mantle: Color::Reset,
        surface: Color::Indexed(8),
        overlay: Color::Indexed(8),
        text: Color::Reset,
        subtext: Color::Indexed(8),
        accent: Color::Reset,
        accent2: Color::Indexed(8),
        green: Color::Indexed(2),
        yellow: Color::Indexed(3),
        red: Color::Indexed(1),
        peach: Color::Indexed(3),
        teal: Color::Indexed(6),
        blue: Color::Indexed(6),
    }
}

pub fn by_name(name: &str) -> Theme {
    match name.trim().to_ascii_lowercase().as_str() {
        "kugelwagen" => Theme {
            name: "kugelwagen",
            // Koolzwart en ivoorwit dragen het scherm; RAL 6012 is het
            // paneelvlak, RAL 1018 het accent en RAL 3003 de alarmkleur.
            // Reset, not charcoal: the terminal's own background (kitty's
            // opacity included) stays visible behind the panels.
            base: Color::Reset,
            mantle: Color::Reset,
            surface: rgb(0x30, 0x3d, 0x3a),
            overlay: rgb(0x6f, 0x6a, 0x5e),
            text: rgb(0xff, 0xff, 0xf0),
            subtext: rgb(0xd9, 0xd3, 0xbd),
            accent: rgb(0xfa, 0xca, 0x30),
            accent2: rgb(0xb0, 0x3a, 0x48),
            green: rgb(0x8f, 0xa8, 0x9e),
            yellow: rgb(0xfa, 0xca, 0x30),
            red: rgb(0xc0, 0x39, 0x4a),
            peach: rgb(0xe0, 0x9a, 0x3a),
            teal: rgb(0x7f, 0x9f, 0x94),
            blue: rgb(0x7f, 0x9f, 0x94),
        },
        "catppuccin-mocha" => Theme {
            name: "catppuccin-mocha",
            base: rgb(0x1e, 0x1e, 0x2e),
            mantle: rgb(0x18, 0x18, 0x25),
            surface: rgb(0x31, 0x32, 0x44),
            overlay: rgb(0x6c, 0x70, 0x86),
            text: rgb(0xcd, 0xd6, 0xf4),
            subtext: rgb(0xa6, 0xad, 0xc8),
            accent: rgb(0xcb, 0xa6, 0xf7),
            accent2: rgb(0x89, 0xb4, 0xfa),
            green: rgb(0xa6, 0xe3, 0xa1),
            yellow: rgb(0xf9, 0xe2, 0xaf),
            red: rgb(0xf3, 0x8b, 0xa8),
            peach: rgb(0xfa, 0xb3, 0x87),
            teal: rgb(0x94, 0xe2, 0xd5),
            blue: rgb(0x89, 0xb4, 0xfa),
        },
        "catppuccin-macchiato" => Theme {
            name: "catppuccin-macchiato",
            base: rgb(0x24, 0x27, 0x3a),
            mantle: rgb(0x1e, 0x20, 0x30),
            surface: rgb(0x36, 0x3a, 0x4f),
            overlay: rgb(0x6e, 0x73, 0x8d),
            text: rgb(0xca, 0xd3, 0xf5),
            subtext: rgb(0xa5, 0xad, 0xcb),
            accent: rgb(0x8a, 0xad, 0xf4),
            accent2: rgb(0xc6, 0xa0, 0xf6),
            green: rgb(0xa6, 0xda, 0x95),
            yellow: rgb(0xee, 0xd4, 0x9f),
            red: rgb(0xed, 0x87, 0x96),
            peach: rgb(0xf5, 0xa9, 0x7f),
            teal: rgb(0x8b, 0xd5, 0xca),
            blue: rgb(0x8a, 0xad, 0xf4),
        },
        "catppuccin-frappe" => Theme {
            name: "catppuccin-frappe",
            base: rgb(0x30, 0x34, 0x46),
            mantle: rgb(0x29, 0x2c, 0x3c),
            surface: rgb(0x41, 0x45, 0x5a),
            overlay: rgb(0x73, 0x79, 0x94),
            text: rgb(0xc6, 0xd0, 0xf5),
            subtext: rgb(0xa5, 0xad, 0xce),
            accent: rgb(0x8c, 0xaa, 0xee),
            accent2: rgb(0xca, 0x9e, 0xe6),
            green: rgb(0xa6, 0xd1, 0x89),
            yellow: rgb(0xe5, 0xc8, 0x90),
            red: rgb(0xe7, 0x82, 0x84),
            peach: rgb(0xef, 0x9e, 0x64),
            teal: rgb(0x81, 0xc8, 0xbe),
            blue: rgb(0x8c, 0xaa, 0xee),
        },
        "tokyo-night" => Theme {
            name: "tokyo-night",
            base: rgb(0x1a, 0x1b, 0x26),
            mantle: rgb(0x16, 0x16, 0x1e),
            surface: rgb(0x24, 0x28, 0x3b),
            overlay: rgb(0x56, 0x5f, 0x89),
            text: rgb(0xc0, 0xca, 0xf5),
            subtext: rgb(0xa9, 0xb1, 0xd6),
            accent: rgb(0x7a, 0xa2, 0xf7),
            accent2: rgb(0xbb, 0x9a, 0xf7),
            green: rgb(0x9e, 0xce, 0x6a),
            yellow: rgb(0xe0, 0xaf, 0x68),
            red: rgb(0xf7, 0x76, 0x8e),
            peach: rgb(0xff, 0x9e, 0x64),
            teal: rgb(0x7d, 0xcf, 0xff),
            blue: rgb(0x7a, 0xa2, 0xf7),
        },
        "gruvbox" => Theme {
            name: "gruvbox",
            base: rgb(0x28, 0x28, 0x28),
            mantle: rgb(0x1d, 0x20, 0x21),
            surface: rgb(0x3c, 0x38, 0x36),
            overlay: rgb(0x92, 0x83, 0x74),
            text: rgb(0xeb, 0xdb, 0xb2),
            subtext: rgb(0xbd, 0xae, 0x93),
            accent: rgb(0x83, 0xa5, 0x98),
            accent2: rgb(0xd3, 0x86, 0x9b),
            green: rgb(0xb8, 0xbb, 0x26),
            yellow: rgb(0xfa, 0xbd, 0x2f),
            red: rgb(0xfb, 0x49, 0x34),
            peach: rgb(0xfe, 0x80, 0x19),
            teal: rgb(0x8e, 0xc0, 0x7c),
            blue: rgb(0x83, 0xa5, 0x98),
        },
        "nord" => Theme {
            name: "nord",
            base: rgb(0x2e, 0x34, 0x40),
            mantle: rgb(0x27, 0x2c, 0x36),
            surface: rgb(0x3b, 0x42, 0x52),
            overlay: rgb(0x61, 0x6e, 0x88),
            text: rgb(0xec, 0xef, 0xf4),
            subtext: rgb(0xd8, 0xde, 0xe9),
            accent: rgb(0x88, 0xc0, 0xd0),
            accent2: rgb(0xb4, 0x8e, 0xad),
            green: rgb(0xa3, 0xbe, 0x8c),
            yellow: rgb(0xeb, 0xcb, 0x8b),
            red: rgb(0xbf, 0x61, 0x6a),
            peach: rgb(0xd0, 0x87, 0x70),
            teal: rgb(0x8f, 0xbc, 0xbb),
            blue: rgb(0x81, 0xa1, 0xc1),
        },
        "dracula" => Theme {
            name: "dracula",
            base: rgb(0x28, 0x2a, 0x36),
            mantle: rgb(0x21, 0x22, 0x2c),
            surface: rgb(0x44, 0x47, 0x5a),
            overlay: rgb(0x62, 0x72, 0xa4),
            text: rgb(0xf8, 0xf8, 0xf2),
            subtext: rgb(0xbf, 0xbf, 0xbf),
            accent: rgb(0xbd, 0x93, 0xf9),
            accent2: rgb(0xff, 0x79, 0xc6),
            green: rgb(0x50, 0xfa, 0x7b),
            yellow: rgb(0xf1, 0xfa, 0x8c),
            red: rgb(0xff, 0x55, 0x55),
            peach: rgb(0xff, 0xb8, 0x6c),
            teal: rgb(0x8b, 0xe9, 0xfd),
            blue: rgb(0x62, 0xd6, 0xe8),
        },
        "one-dark" => Theme {
            name: "one-dark",
            base: rgb(0x28, 0x2c, 0x34),
            mantle: rgb(0x21, 0x24, 0x2b),
            surface: rgb(0x3e, 0x44, 0x51),
            overlay: rgb(0x5c, 0x63, 0x70),
            text: rgb(0xab, 0xb2, 0xbf),
            subtext: rgb(0x8b, 0x92, 0xa0),
            accent: rgb(0x61, 0xaf, 0xef),
            accent2: rgb(0xc6, 0x78, 0xdd),
            green: rgb(0x98, 0xc3, 0x79),
            yellow: rgb(0xe5, 0xc0, 0x7b),
            red: rgb(0xe0, 0x6c, 0x75),
            peach: rgb(0xd1, 0x9a, 0x66),
            teal: rgb(0x56, 0xb6, 0xc2),
            blue: rgb(0x61, 0xaf, 0xef),
        },
        "everforest" => Theme {
            name: "everforest",
            base: rgb(0x2d, 0x35, 0x3b),
            mantle: rgb(0x23, 0x2a, 0x2f),
            surface: rgb(0x34, 0x3f, 0x44),
            overlay: rgb(0x85, 0x92, 0x89),
            text: rgb(0xd3, 0xc6, 0xaa),
            subtext: rgb(0xb8, 0xae, 0x96),
            accent: rgb(0xa7, 0xc0, 0x80),
            accent2: rgb(0xd6, 0x99, 0xb6),
            green: rgb(0xa7, 0xc0, 0x80),
            yellow: rgb(0xdb, 0xbc, 0x7f),
            red: rgb(0xe6, 0x7e, 0x80),
            peach: rgb(0xe6, 0x98, 0x75),
            teal: rgb(0x83, 0xc0, 0x92),
            blue: rgb(0x7f, 0xbb, 0xb3),
        },
        "solarized-light" => Theme {
            name: "solarized-light",
            base: rgb(0xfd, 0xf6, 0xe3),
            mantle: rgb(0xee, 0xe8, 0xd5),
            surface: rgb(0xe5, 0xdd, 0xc8),
            overlay: rgb(0x93, 0xa1, 0xa1),
            text: rgb(0x65, 0x7b, 0x83),
            subtext: rgb(0x83, 0x94, 0x96),
            accent: rgb(0x26, 0x8b, 0xd2),
            accent2: rgb(0xd3, 0x36, 0x82),
            green: rgb(0x85, 0x99, 0x00),
            yellow: rgb(0xb5, 0x89, 0x00),
            red: rgb(0xdc, 0x32, 0x2f),
            peach: rgb(0xcb, 0x4b, 0x16),
            teal: rgb(0x2a, 0xa1, 0x98),
            blue: rgb(0x26, 0x8b, 0xd2),
        },
        _ => terminal_theme(),
    }
}
