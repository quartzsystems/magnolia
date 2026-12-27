// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use serde::{Deserialize, Deserializer, de::Error};

/// Reads an integer and rejects it outside `MIN..=MAX`.
pub fn int<'de, D, const MIN: i32, const MAX: i32>(deserializer: D) -> Result<i32, D::Error>
where
    D: Deserializer<'de>,
{
    let value = i64::deserialize(deserializer)?;
    i32::try_from(value)
        .ok()
        .filter(|v| (MIN..=MAX).contains(v))
        .ok_or_else(|| D::Error::custom(format!("{value} is not between {MIN} and {MAX}")))
}

/// Reads a number and rejects it outside `-1.0..=1.0`.
pub fn unit<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    let value = f64::deserialize(deserializer)?;
    if (-1.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(D::Error::custom(format!(
            "{value} is not between -1.0 and 1.0"
        )))
    }
}
