#[derive(Debug, Clone, PartialEq)]
pub enum ConfigToken {
    String(String),
    Float(f32),
    Number(i32),
}

impl From<ConfigToken> for String {
    fn from(value: ConfigToken) -> Self {
        match value {
            ConfigToken::String(s) => s.clone(),
            _ => Default::default(),
        }
    }
}

impl From<ConfigToken> for i32 {
    fn from(value: ConfigToken) -> Self {
        match value {
            ConfigToken::Number(value) => value,
            _ => Default::default(),
        }
    }
}

impl From<ConfigToken> for f32 {
    fn from(value: ConfigToken) -> Self {
        match value {
            ConfigToken::Float(value) => value,
            ConfigToken::Number(value) => value as f32,
            _ => Default::default(),
        }
    }
}

impl From<ConfigToken> for bool {
    fn from(value: ConfigToken) -> Self {
        // true == "true" || "on"
        // false == "false" || "off" || <anything else>
        match value {
            ConfigToken::String(s) => {
                s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("on")
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Params(Vec<ConfigToken>);

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigLine {
    /// One-based line number in the source file, counting blank lines and comments.
    pub line_number: usize,
    /// The first token on the line, which identifies the configuration entry.
    pub key: String,
    /// Parsed values following the key, in source order. May be empty for flags.
    pub params: Params,
}

impl ConfigLine {
    pub fn params(&self) -> &[ConfigToken] {
        &self.params.0
    }

    pub fn param<T: From<ConfigToken> + Default>(&self, index: usize) -> T {
        self.params
            .0
            .get(index)
            .cloned()
            .map(T::from)
            .unwrap_or_default()
    }

    pub fn maybe_param<T: From<ConfigToken> + Default>(&self, index: usize) -> Option<T> {
        self.params.0.get(index).map(|t| T::from(t.clone()))
    }

    pub fn string(&self, index: usize) -> String {
        self.param::<String>(index)
    }
}

fn parse_string(chars: &mut std::iter::Peekable<std::str::Chars>) -> Option<String> {
    while chars.peek().is_some_and(|c| c.is_whitespace()) {
        chars.next(); // Skip leading whitespace
    }

    let mut result = String::new();

    match chars.peek()? {
        '"' => {
            chars.next(); // Skip opening quote
            while let Some(&ch) = chars.peek() {
                chars.next();
                if ch == '"' {
                    break;
                }
                result.push(ch);
            }
        }
        _ => {
            while let Some(&ch) = chars.peek() {
                if ch.is_whitespace() {
                    break;
                }
                result.push(ch);
                chars.next();
            }
        }
    }

    Some(result)
}

/// Parses a source line at its original position, skipping comments and blank lines.
fn parse_line_at(line: &str, line_number: usize) -> Option<ConfigLine> {
    let line = line.trim();
    if line.is_empty() || line.starts_with(';') {
        return None;
    }

    let mut chars = line.chars().peekable();

    let key = parse_string(&mut chars)?;

    let mut params = Vec::new();
    while let Some(param_str) = parse_string(&mut chars) {
        if let Ok(num) = param_str.parse::<i32>() {
            params.push(ConfigToken::Number(num));
        } else if let Ok(num) = param_str.parse::<f32>() {
            params.push(ConfigToken::Float(num));
        } else {
            params.push(ConfigToken::String(param_str));
        }
    }

    Some(ConfigLine {
        line_number,
        key,
        params: Params(params),
    })
}

pub struct ConfigLines {
    lines: Vec<ConfigLine>,
}

impl ConfigLines {
    /// Parses configuration entries while retaining their original line numbers.
    pub fn parse(s: &str) -> Self {
        Self {
            lines: s
                .lines()
                .enumerate()
                .filter_map(|(index, text)| parse_line_at(text, index + 1))
                .collect(),
        }
    }

    /// Borrows the parsed entries in file order.
    pub fn iter(&self) -> impl Iterator<Item = &ConfigLine> {
        self.lines.iter()
    }

    /// Consumes the parsed entries in file order.
    pub fn into_iter(self) -> impl Iterator<Item = ConfigLine> {
        self.lines.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Skipping comments and empty lines preserves each entry's original position.
    #[test]
    fn entries_keep_source_line_numbers() {
        let lines = ConfigLines::parse("FIRST\r\n\r\n  ; comment\r\nSECOND");
        assert_eq!(
            lines
                .iter()
                .map(|line| line.line_number)
                .collect::<Vec<_>>(),
            [1, 4]
        );
        assert_eq!(lines.into_iter().last().unwrap().line_number, 4);
    }
}
