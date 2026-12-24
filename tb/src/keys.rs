//! The keys of a watch.

use crate::view::Move;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// what a key asks for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Go(Move),
    Quit,
}

pub struct Keys;

impl Keys {
    pub fn action(key: KeyEvent) -> Option<Action> {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        Some(match key.code {
            KeyCode::Char('c') if control => Action::Quit,
            KeyCode::Left if shift => Action::Go(Move::PageEarlier),
            KeyCode::Right if shift => Action::Go(Move::PageLater),
            KeyCode::Char('h' | 'a') | KeyCode::Left => Action::Go(Move::Earlier),
            KeyCode::Char('l' | 'd') | KeyCode::Right => Action::Go(Move::Later),
            KeyCode::Char('k' | 'w') | KeyCode::Up => Action::Go(Move::ZoomIn),
            KeyCode::Char('j' | 's') | KeyCode::Down => Action::Go(Move::ZoomOut),
            KeyCode::Char('t') | KeyCode::Home => Action::Go(Move::Reset),
            KeyCode::Char('q') => Action::Quit,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn each_key_gives_its_action() {
        for (keys, want) in [
            ("ha", Action::Go(Move::Earlier)),
            ("ld", Action::Go(Move::Later)),
            ("kw", Action::Go(Move::ZoomIn)),
            ("js", Action::Go(Move::ZoomOut)),
            ("t", Action::Go(Move::Reset)),
            ("q", Action::Quit),
        ] {
            for c in keys.chars() {
                assert_eq!(Keys::action(key(KeyCode::Char(c))), Some(want), "{c}");
            }
        }
        assert_eq!(Keys::action(key(KeyCode::Left)), Some(Action::Go(Move::Earlier)));
        assert_eq!(Keys::action(key(KeyCode::Right)), Some(Action::Go(Move::Later)));
        assert_eq!(Keys::action(key(KeyCode::Up)), Some(Action::Go(Move::ZoomIn)));
        assert_eq!(Keys::action(key(KeyCode::Down)), Some(Action::Go(Move::ZoomOut)));
        assert_eq!(Keys::action(key(KeyCode::Home)), Some(Action::Go(Move::Reset)));
        assert_eq!(Keys::action(KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT)), Some(Action::Go(Move::PageEarlier)));
        assert_eq!(Keys::action(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT)), Some(Action::Go(Move::PageLater)));
        assert_eq!(Keys::action(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)), Some(Action::Quit));
        assert_eq!(Keys::action(key(KeyCode::Char('x'))), None);
        assert_eq!(Keys::action(key(KeyCode::Char('c'))), None);
    }
}
