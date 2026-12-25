//! The menus, and `ait use`.

use std::io::IsTerminal;
use std::time::Duration;

use super::args::MenuKind;
use super::{Ait, Failure, Outcome};
use crate::client::Client;
use crate::menu::{self, Item, Menu, Outcome as Choice};
use crate::protocol::Kind;

const ACTIONS: [(&str, &str); 8] = [
    ("why", "Explain what just went wrong"),
    ("here", "Describe this project"),
    ("me", "How you use the terminal"),
    ("use", "Choose an AI provider"),
    ("models", "Find the fastest model"),
    ("doctor", "Check the setup"),
    ("update", "Get the latest version"),
    ("log", "Show the daemon's log"),
];
/// A menu that takes longer to open is worse than none.
const PATIENCE: Duration = Duration::from_secs(10);

impl Ait {
    /// Shows a menu and prints the choice; fails silently when it's closed without one.
    pub(super) fn menu(&self, kind: MenuKind) -> Outcome {
        let choice = match kind {
            MenuKind::Actions => self.choose_action()?,
            MenuKind::Providers => self.choose_provider()?,
            MenuKind::Next { payload, query } => {
                self.choose_from("What next?", Kind::Menu, &payload, &query)?
            }
        };
        println!("{}", choice.ok_or_else(Failure::silent)?);
        Ok(())
    }

    pub(super) fn choose_action(&self) -> Outcome<Option<String>> {
        let items = ACTIONS.iter().map(|(name, note)| Item::new(*name, *note)).collect();
        self.choose(Menu::new("Shelldon", items, ""))
    }

    pub(super) fn switch_provider(&self, provider: Option<String>) -> Outcome {
        let provider = match provider {
            Some(provider) => provider,
            None if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() => {
                let Some(choice) = self.choose_provider()? else { return Ok(()) };
                choice
            }
            None => return Err(Failure::new("usage: ait use <provider>|auto")),
        };
        self.show(Kind::Use, &provider)
    }

    fn choose_provider(&self) -> Outcome<Option<String>> {
        self.choose_from("Choose an AI", Kind::Providers, "", "")
    }

    /// A menu of what the daemon answers.
    fn choose_from(
        &self,
        title: &str,
        kind: Kind,
        payload: &str,
        query: &str,
    ) -> Outcome<Option<String>> {
        let client = Client::new(&self.config).with_timeout(PATIENCE);
        client.start()?;
        let items = Item::decode_all(&client.request(kind, payload)?);
        self.choose(Menu::new(title, items, query))
    }

    fn choose(&self, mut menu: Menu) -> Outcome<Option<String>> {
        Ok(match menu::choose(&mut menu, self.config.theme())? {
            Choice::Taken(value) => Some(value),
            Choice::Closed => None,
        })
    }
}
