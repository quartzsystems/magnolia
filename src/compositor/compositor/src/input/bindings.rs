// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use config::{Chord, Config, ConfigError};
use ipc::Action;
use smithay::input::keyboard::{Keysym, ModifiersState, keysyms, xkb};

/// The modifier that `Mod` stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKey {
    Super,
    /// For nested use, where the host desktop keeps Super for itself.
    Alt,
}

/// Modifiers that have to be held, all others must not be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    ctrl: bool,
    alt: bool,
    shift: bool,
    logo: bool,
}

/// The config's key bindings in a form that can be compared to key presses.
#[derive(Debug, Default)]
pub struct Bindings(Vec<(Held, Keysym, Action)>);

impl Bindings {
    pub fn new(config: &Config, mod_key: ModKey) -> Result<Self, ConfigError> {
        config
            .bindings
            .0
            .iter()
            .filter(|(_, action)| **action != Action::None)
            .map(|(chord, action)| {
                let m = chord.modifiers;
                let held = Held {
                    ctrl: m.ctrl,
                    alt: m.alt || (m.mod_ && mod_key == ModKey::Alt),
                    shift: m.shift,
                    logo: m.logo || (m.mod_ && mod_key == ModKey::Super),
                };
                Ok((held, find_key(chord)?, action.clone()))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The action for a key press. `key` is the symbol without modifiers.
    pub fn find(&self, modifiers: &ModifiersState, key: Keysym) -> Option<&Action> {
        let held = Held {
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
            logo: modifiers.logo,
        };
        self.0
            .iter()
            .find(|(h, k, _)| *h == held && *k == key)
            .map(|(_, _, action)| action)
    }
}

fn find_key(chord: &Chord) -> Result<Keysym, ConfigError> {
    let exact = xkb::keysym_from_name(&chord.key, xkb::KEYSYM_NO_FLAGS);
    let key = if exact.raw() == keysyms::KEY_NoSymbol {
        xkb::keysym_from_name(&chord.key, xkb::KEYSYM_CASE_INSENSITIVE)
    } else {
        exact
    };
    if key.raw() == keysyms::KEY_NoSymbol {
        return Err(ConfigError::general(format!(
            "bindings: `{chord}`: there is no key named `{}`",
            chord.key
        )));
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modifiers(alt: bool, shift: bool, logo: bool) -> ModifiersState {
        ModifiersState {
            alt,
            shift,
            logo,
            ..ModifiersState::default()
        }
    }

    #[test]
    fn mod_is_super_or_alt() {
        let config = Config::default();
        let bindings = Bindings::new(&config, ModKey::Super).unwrap();
        let find = |m, key| bindings.find(&m, key).cloned();
        assert_eq!(
            find(modifiers(false, false, true), Keysym::q),
            Some(Action::CloseWindow)
        );
        assert_eq!(find(modifiers(true, false, false), Keysym::q), None);
        assert_eq!(find(modifiers(false, true, true), Keysym::q), None);
        assert_eq!(
            find(modifiers(false, true, true), Keysym::e),
            Some(Action::Exit)
        );

        let bindings = Bindings::new(&config, ModKey::Alt).unwrap();
        assert_eq!(
            bindings.find(&modifiers(true, false, false), Keysym::Return),
            Some(&Action::Spawn(vec!["foot".into()]))
        );
    }

    #[test]
    fn unknown_keys_are_errors() {
        let config = |key: &str| {
            Config::parse(&format!("[bindings]\n\"Mod+{key}\" = \"close-window\"\n")).unwrap()
        };
        assert!(Bindings::new(&config("F5"), ModKey::Alt).is_ok());
        assert!(Bindings::new(&config("tab"), ModKey::Alt).is_ok());
        let error = Bindings::new(&config("Entr"), ModKey::Alt).unwrap_err();
        assert!(error.to_string().contains("`Entr`"), "{error}");
    }

    #[test]
    fn none_removes_a_binding() {
        let config = Config::parse("[bindings]\n\"Mod+Q\" = \"none\"\n").unwrap();
        let bindings = Bindings::new(&config, ModKey::Alt).unwrap();
        assert_eq!(
            bindings.find(&modifiers(true, false, false), Keysym::q),
            None
        );
    }
}
