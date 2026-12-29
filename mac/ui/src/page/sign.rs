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
    Aloud,

    Find,
    // Before what one can try, and once they have.
    Ring,
    Tick,

    // Of who thinks.
    Laptop,
    Server,
    Others,
    Gear,
    Power,

    // Of what one can say.
    Voice,
    Tabs,
    Pencil,
    Mac,
    Folder,
    Bookmark,
    Route,
    Terminal,
    /// Whoever uses it.
    Me,

    /// The way back.
    Back,
}

impl Sign {
    #[cfg(test)]
    pub const ALL: [Sign; 44] = [
        Sign::Laptop,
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
        Sign::Aloud,
        Sign::Find,
        Sign::Ring,
        Sign::Tick,
        Sign::Gear,
        Sign::Power,
        Sign::Voice,
        Sign::Tabs,
        Sign::Pencil,
        Sign::Mac,
        Sign::Folder,
        Sign::Bookmark,
        Sign::Route,
        Sign::Terminal,
        Sign::Me,
        Sign::Back,
    ];
}
