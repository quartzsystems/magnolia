// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{collections::BTreeMap, fmt, str::FromStr};

use ipc::{Action, Direction};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// Key bindings. The file's entries are added to the defaults and win over
/// them; binding a key to `none` removes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Bindings(pub BTreeMap<Chord, Action>);

impl Default for Bindings {
    fn default() -> Self {
        let chord = |modifiers, key: &str| Chord {
            modifiers,
            key: key.to_owned(),
        };
        let mod_ = Modifiers {
            mod_: true,
            ..Modifiers::default()
        };
        let mod_shift = Modifiers {
            shift: true,
            ..mod_
        };
        let quarter = Action::SnapQuarter;
        Self(BTreeMap::from([
            (chord(mod_, "Return"), Action::Spawn(vec!["foot".into()])),
            (chord(mod_, "q"), Action::CloseWindow),
            (chord(mod_, "Tab"), Action::NextWindow),
            (chord(mod_, "Left"), Action::SnapLeft),
            (chord(mod_, "Right"), Action::SnapRight),
            (chord(mod_, "Up"), Action::MaximizeWindow),
            (chord(mod_, "Down"), Action::RestoreOrMinimizeWindow),
            (chord(mod_shift, "Left"), quarter(Direction::Left)),
            (chord(mod_shift, "Right"), quarter(Direction::Right)),
            (chord(mod_shift, "Up"), quarter(Direction::Up)),
            (chord(mod_shift, "Down"), quarter(Direction::Down)),
            (chord(mod_, "f"), Action::ToggleFullscreen),
            (chord(mod_, "1"), Action::Workspace(1)),
            (chord(mod_, "2"), Action::Workspace(2)),
            (chord(mod_, "3"), Action::Workspace(3)),
            (chord(mod_, "4"), Action::Workspace(4)),
            (chord(mod_shift, "1"), Action::MoveToWorkspace(1)),
            (chord(mod_shift, "2"), Action::MoveToWorkspace(2)),
            (chord(mod_shift, "3"), Action::MoveToWorkspace(3)),
            (chord(mod_shift, "4"), Action::MoveToWorkspace(4)),
            (chord(mod_shift, "r"), Action::ReloadConfig),
            (chord(mod_shift, "e"), Action::Exit),
        ]))
    }
}

impl<'de> Deserialize<'de> for Bindings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut all = Self::default();
        all.0
            .extend(BTreeMap::<Chord, Action>::deserialize(deserializer)?);
        Ok(all)
    }
}

/// Modifier keys that have to be held. `mod_` is Super, or Alt when nested.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Modifiers {
    pub mod_: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
}

/// A key with modifiers, written like `Mod+Shift+R`.
///
/// `key` is an XKB key name. Single letters are lowercase, because Shift is
/// matched separately. Whether the name exists is checked by the compositor,
/// which has XKB at hand.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Chord {
    pub modifiers: Modifiers,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChordError {
    #[error("`{0}` has no key")]
    NoKey(String),
    #[error("`{0}` is not a modifier, expected one of `Mod`, `Ctrl`, `Alt`, `Shift`, `Super`")]
    UnknownModifier(String),
}

impl FromStr for Chord {
    type Err = ChordError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut parts: Vec<&str> = s.split('+').map(str::trim).collect();
        let key = parts
            .pop()
            .filter(|key| !key.is_empty())
            .ok_or_else(|| ChordError::NoKey(s.to_owned()))?;

        let mut modifiers = Modifiers::default();
        for part in parts {
            match part.to_ascii_lowercase().as_str() {
                "mod" => modifiers.mod_ = true,
                "ctrl" | "control" => modifiers.ctrl = true,
                "alt" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                "super" => modifiers.logo = true,
                _ => return Err(ChordError::UnknownModifier(part.to_owned())),
            }
        }
        let key = match key.to_ascii_lowercase() {
            lower if lower == "enter" => "Return".to_owned(),
            lower if key.chars().count() == 1 => lower,
            _ => key.to_owned(),
        };
        Ok(Self { modifiers, key })
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Modifiers {
            mod_,
            ctrl,
            alt,
            shift,
            logo,
        } = self.modifiers;
        for (held, name) in [
            (mod_, "Mod"),
            (ctrl, "Ctrl"),
            (alt, "Alt"),
            (shift, "Shift"),
            (logo, "Super"),
        ] {
            if held {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(&self.key)
    }
}

impl Serialize for Chord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Chord {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}
