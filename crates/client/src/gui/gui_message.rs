//! `GuiMessage`: a line of chat and how many ticks it has been shown (Java: `net.minecraft.client.GuiMessage`).

/// See the module docs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMessage {
    pub string: String,
    pub ticks: i32,
}

impl GuiMessage {
    pub fn new(string: String) -> Self {
        GuiMessage { string, ticks: 0 }
    }
}
