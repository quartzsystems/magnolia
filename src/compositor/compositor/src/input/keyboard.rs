// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use config::{Config, ConfigError, Keyboard};
use smithay::{
    backend::input::{Event, InputBackend, InputTime, KeyState, KeyboardKeyEvent},
    input::keyboard::{FilterResult, Keycode, XkbConfig, xkb},
    utils::SERIAL_COUNTER,
};
use tracing::warn;

use super::bindings::ModKey;
use crate::state::State;

pub fn xkb_config(keyboard: &Keyboard) -> XkbConfig<'_> {
    XkbConfig {
        rules: "",
        model: &keyboard.model,
        layout: &keyboard.layout,
        variant: &keyboard.variant,
        options: Some(keyboard.options.clone()).filter(|o| !o.is_empty()),
    }
}

/// Finds mistakes in a config that only XKB can see.
pub fn check(config: &Config) -> Result<(), ConfigError> {
    let settings = &config.input.keyboard;
    let xkb = xkb_config(settings);
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    xkb::Keymap::new_from_names(
        &context,
        xkb.rules,
        xkb.model,
        xkb.layout,
        xkb.variant,
        xkb.options,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .map(|_| ())
    .ok_or_else(|| {
        ConfigError::general(format!(
            "input.keyboard: there is no layout `{}` with variant `{}`, model `{}` and options `{}`",
            settings.layout, settings.variant, settings.model, settings.options
        ))
    })
}

impl State {
    pub fn key_event<B: InputBackend>(&mut self, event: &B::KeyboardKeyEvent) {
        self.key(event.key_code(), event.state(), event.time());
    }

    /// Runs the action bound to a key, or passes the key to the focused
    /// client.
    pub fn key(&mut self, code: Keycode, key_state: KeyState, time: InputTime) {
        let keyboard = self.keyboard.clone();
        let serial = SERIAL_COUNTER.next_serial();
        let action = keyboard.input(
            self,
            code,
            key_state,
            serial,
            time,
            |state, modifiers, key| {
                if key_state == KeyState::Released {
                    // A client that did not see a key go down must not see it
                    // come up either.
                    let held = state.intercepted_keys.len();
                    state.intercepted_keys.retain(|k| *k != code);
                    return if state.intercepted_keys.len() < held {
                        FilterResult::Intercept(None)
                    } else {
                        FilterResult::Forward
                    };
                }
                let action = key
                    .raw_latin_sym_or_raw_current_sym()
                    .and_then(|sym| state.bindings.find(modifiers, sym))
                    .cloned();
                match action {
                    Some(action) => {
                        state.intercepted_keys.push(code);
                        FilterResult::Intercept(Some(action))
                    }
                    None => FilterResult::Forward,
                }
            },
        );
        if let Some(action) = action.flatten()
            && let Err(e) = self.run_action(&action)
        {
            warn!("{e}");
        }
    }

    /// Whether the modifier that `Mod` stands for is held.
    pub fn mod_is_held(&self) -> bool {
        let modifiers = self.keyboard.modifier_state();
        match self.backend.mod_key() {
            ModKey::Super => modifiers.logo,
            ModKey::Alt => modifiers.alt,
        }
    }

    /// Lets go of every key. Once the host takes the keyboard away, it no
    /// longer tells us about keys that are released.
    pub fn release_all_keys(&mut self) {
        for code in self.keyboard.pressed_keys() {
            self.key(code, KeyState::Released, InputTime::now());
        }
    }
}
