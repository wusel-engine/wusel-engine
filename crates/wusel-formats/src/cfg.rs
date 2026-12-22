//! Text configuration files (`Config/*.cfg`): `[SECTION]` headers, `{ …
//! }` blocks, `name = value` lines; values are ints (with `<DEFINE>`
//! lookup), floats, quoted strings or int arrays (`name[N] = a, b, …,`).

use crate::gamedata::{Names, atoi};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i32),
    Float(f32),
    Str(String),
    Array(Vec<i32>),
}

/// Sections (upper-cased) → variables. Later loads override earlier ones.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub sections: HashMap<String, HashMap<String, Value>>,
}

impl Config {
    pub fn int(&self, section: &str, name: &str, default: i32) -> i32 {
        match self.get(section, name) {
            Some(Value::Int(v)) => *v,
            Some(Value::Float(f)) => *f as i32,
            _ => default,
        }
    }

    pub fn get(&self, section: &str, name: &str) -> Option<&Value> {
        self.sections.get(&section.to_ascii_uppercase())?.get(name)
    }

    /// Parse `text` and merge it in. `only` restricts to one section.
    pub fn load_str(&mut self, text: &str, names: &Names, only: Option<&str>) {
        let lines: Vec<&str> = text.split(['\r', '\n']).collect();
        let mut i = 0;
        let mut section: Option<String> = None;
        let mut in_block = false;
        while i < lines.len() {
            let raw = lines[i];
            i += 1;
            if raw.starts_with(';') {
                continue;
            }
            let line = raw.trim_start_matches([' ', '\t']);
            if line.is_empty() {
                continue;
            }
            if !in_block {
                if let (Some(a), Some(b)) = (line.find('['), line.find(']')) {
                    if a < b {
                        section = Some(line[a + 1..b].to_ascii_uppercase());
                        continue;
                    }
                }
                if line.starts_with('{') && section.is_some() {
                    in_block = true;
                }
                continue;
            }
            if line.starts_with('}') {
                in_block = false;
                section = None;
                continue;
            }
            let Some(sec) = section.clone() else { continue };
            if only.is_some_and(|o| !o.eq_ignore_ascii_case(&sec)) {
                continue;
            }
            let Some(eq) = line.find('=') else { continue };
            let name_full = line[..eq].split([' ', '\t']).next().unwrap_or("");
            let value = line[eq + 1..].trim_matches([' ', '\t']);
            let entry = if let (Some(a), Some(b)) = (name_full.find('['), name_full.find(']')) {
                let n = atoi(&name_full[a + 1..b]).clamp(0, 255) as usize;
                let mut items: Vec<i32> = Vec::new();
                let mut rest = value.to_string();
                loop {
                    let mut parts: Vec<&str> = rest.split(',').collect();
                    parts.pop(); // text after the last comma is ignored
                    for p in parts {
                        if items.len() < n {
                            items.push(parse_int(p.trim(), names));
                        }
                    }
                    if items.len() >= n || i >= lines.len() {
                        break;
                    }
                    rest = lines[i].trim().to_string();
                    i += 1;
                }
                (name_full[..a].to_string(), Value::Array(items))
            } else if value.contains('"') {
                let s = value
                    .get(1..value.len().saturating_sub(1))
                    .unwrap_or("")
                    .to_string();
                (name_full.to_string(), Value::Str(s))
            } else if value.contains('.') {
                (
                    name_full.to_string(),
                    Value::Float(value.parse().unwrap_or(0.0)),
                )
            } else {
                (name_full.to_string(), Value::Int(parse_int(value, names)))
            };
            self.sections
                .entry(sec)
                .or_default()
                .insert(entry.0, entry.1);
        }
    }
}

fn parse_int(v: &str, names: &Names) -> i32 {
    match (v.find('<'), v.find('>')) {
        (Some(a), Some(b)) if a < b => names.g(&v[a + 1..b]),
        _ => atoi(v),
    }
}
