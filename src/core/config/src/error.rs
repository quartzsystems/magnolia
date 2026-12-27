// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{fmt, path::PathBuf};

/// Why a config file was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub struct ConfigError {
    /// The file, once known.
    pub path: Option<PathBuf>,
    /// 1-based line, if the error belongs to one.
    pub line: Option<usize>,
    /// The text of that line.
    pub source_line: Option<String>,
    pub message: String,
}

impl ConfigError {
    /// An error about the file as a whole.
    pub fn general(message: impl Into<String>) -> Self {
        Self {
            path: None,
            line: None,
            source_line: None,
            message: message.into(),
        }
    }

    pub(crate) fn from_toml(text: &str, error: &toml::de::Error) -> Self {
        let line = error.span().map(|span| {
            text.bytes()
                .take(span.start)
                .filter(|b| *b == b'\n')
                .count()
                + 1
        });
        Self {
            path: None,
            line,
            source_line: line
                .and_then(|n| text.lines().nth(n - 1))
                .map(|l| l.trim().to_owned()),
            message: describe(error.message()),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(path) = &self.path {
            write!(f, "{}: ", path.display())?;
        }
        if let Some(line) = self.line {
            write!(f, "line {line}: ")?;
        }
        f.write_str(&self.message)?;
        if let Some(source) = self.source_line.as_deref().filter(|s| !s.is_empty()) {
            write!(f, "\n    {source}")?;
        }
        Ok(())
    }
}

/// Serde reports an unknown name followed by every valid one, each in
/// backticks. Turns that into a suggestion of the closest.
fn describe(message: &str) -> String {
    let mut quoted = message.split('`').skip(1).step_by(2);
    let kind = if message.starts_with("unknown field") {
        "key"
    } else if message.starts_with("unknown variant") {
        "value"
    } else {
        return message.trim().replace('\n', ", ");
    };
    let Some(found) = quoted.next() else {
        return message.to_owned();
    };
    let closest = quoted
        .max_by(|a, b| strsim::jaro_winkler(found, a).total_cmp(&strsim::jaro_winkler(found, b)));
    match closest {
        Some(closest) => format!("unknown {kind} `{found}`, did you mean `{closest}`?"),
        None => format!("unknown {kind} `{found}`"),
    }
}
