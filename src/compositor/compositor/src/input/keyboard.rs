// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use config::{Config, ConfigError, Keyboard};
use smithay::input::keyboard::{XkbConfig, xkb};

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
