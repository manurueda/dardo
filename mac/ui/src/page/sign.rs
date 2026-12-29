//! The signs of the window: what a page is about, or a row, at one glance.

/// What thinks for Dardo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Claude,
    /// Whether its key has it is one line, `ON_CHATGPT` in `pages/minds.rs`.
    #[allow(dead_code)]
    ChatGpt,
    Gemini,
}

impl Service {
    pub fn name(self) -> &'static str {
        match self {
            Service::Claude => "Claude",
            Service::ChatGpt => "ChatGPT",
            Service::Gemini => "Gemini",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    // Of the pages.
    Spark,
    Gift,
    Words,
    Shortcuts,
    History,
    Microphone,
    Timer,
    Shield,

    // Of what one sets.
    Behind,
    Size,
    Login,
    Plug,
    Arrow,
    List,
    Screen,
    Gauge,
    Globe,
    Ask,
    Bolt,
    Send,
    Pay,
    Key,
    /// One of the keyboard.
    Press,
    Record,
    Chart,
    Voice,

    Find,
    Tick,
    // Of who thinks.
    Mac,
    Server,
    Others,
    Gear,
    Power,
}

impl Sign {
    #[cfg(test)]
    pub const ALL: [Sign; 33] = [
        Sign::Mac,
        Sign::Server,
        Sign::Others,
        Sign::Spark,
        Sign::Gift,
        Sign::Words,
        Sign::Shortcuts,
        Sign::History,
        Sign::Microphone,
        Sign::Timer,
        Sign::Shield,
        Sign::Behind,
        Sign::Size,
        Sign::Login,
        Sign::Plug,
        Sign::Arrow,
        Sign::List,
        Sign::Screen,
        Sign::Gauge,
        Sign::Globe,
        Sign::Ask,
        Sign::Bolt,
        Sign::Send,
        Sign::Pay,
        Sign::Key,
        Sign::Press,
        Sign::Record,
        Sign::Chart,
        Sign::Voice,
        Sign::Find,
        Sign::Tick,
        Sign::Gear,
        Sign::Power,
    ];
}
