//! This port's tabs: the host crate's, and *Controls* for the controller and joysticks, which no
//! other port has yet. How they are laid out and changed is the host crate's
//! (`recomp_host::tabs`). A new variant there would have to be known to every
//! port's launcher, so it moves there when the next port gets the tab.

use recomp_host::tabs;

/// In the order of the bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Main,
    Graphics,
    Sound,
    Controls,
    Hotkeys,
    Advanced,
}

impl Tab {
    pub fn label(self) -> &'static str {
        match self {
            Tab::Main => tabs::Tab::Main.label(),
            Tab::Graphics => tabs::Tab::Graphics.label(),
            Tab::Sound => tabs::Tab::Sound.label(),
            Tab::Controls => "Controls",
            Tab::Hotkeys => tabs::Tab::Hotkeys.label(),
            Tab::Advanced => tabs::Tab::Advanced.label(),
        }
    }

    /// A switch's or mod's label and its tab (`recomp_host::tabs::Tab::split_label`).
    pub fn split_label(label: &str) -> (&str, Tab) {
        let (label, tab) = tabs::Tab::split_label(label);
        let tab = match tab {
            tabs::Tab::Main => Tab::Main,
            tabs::Tab::Graphics => Tab::Graphics,
            tabs::Tab::Sound => Tab::Sound,
            tabs::Tab::Hotkeys => Tab::Hotkeys,
            tabs::Tab::Advanced => Tab::Advanced,
        };
        (label, tab)
    }
}

pub fn labels(tabs: &[Tab]) -> Vec<&'static str> {
    tabs.iter().map(|tab| tab.label()).collect()
}
