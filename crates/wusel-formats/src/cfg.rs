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
            let bounds = name_full.find('[').zip(name_full.find(']')).filter(|(a, b)| a < b);
            let entry = if let Some((a, b)) = bounds {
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
                    Value::Float(atof(value)),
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

/// C `atof`: the number at the start (a comment may follow: `3 ; min. amount`), else 0.
fn atof(s: &str) -> f32 {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let mut end = usize::from(s.starts_with(['-', '+']));
    end += digits(&s[end..]);
    if s[end..].starts_with('.') {
        end += 1 + digits(&s[end + 1..]);
    }
    s[..end].parse().unwrap_or(0.0)
}

fn parse_int(v: &str, names: &Names) -> i32 {
    match (v.find('<'), v.find('>')) {
        (Some(a), Some(b)) if a < b => names.g(&v[a + 1..b]),
        _ => atoi(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_behind_numbers() {
        let mut c = Config::default();
        let text = "[ANIMALS]\n{\n\tMANY = 1000 \t; at most\n\tFISH = 3\t; min. amount\n\tFLOWERS = 20 ; kinds 1..3\n\tHALF = 0.5\n\tCOLD = -2.5 ; degrees\n\tNONE = .\n}\n";
        c.load_str(text, &Names::default(), None);
        let int = |name| c.int("ANIMALS", name, 7);
        assert_eq!((int("MANY"), int("FISH"), int("FLOWERS"), int("COLD"), int("NONE")), (1000, 3, 20, -2, 0));
        assert_eq!(c.get("ANIMALS", "HALF"), Some(&Value::Float(0.5)));
    }

    #[test]
    fn brackets_the_wrong_way_round() {
        let mut c = Config::default();
        let text = "]a[\n[ANIMALS]\n{\n\t]MANY[ = 1\n\t]FEW[ = 1, 2,\n\tFISH = 3\n\tBIRDS[2] = 4, 5,\n}\n";
        c.load_str(text, &Names::default(), None);
        assert_eq!(c.int("ANIMALS", "FISH", 7), 3);
        assert_eq!(c.get("ANIMALS", "BIRDS"), Some(&Value::Array(vec![4, 5])));
    }
}
