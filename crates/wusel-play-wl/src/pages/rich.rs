// SPDX-License-Identifier: GPL-3.0-or-later

//! Texts of the data with their headings, lists and pictures, as nodes. The
//! original has a small language like that of web pages for them; what its
//! scripts make with it are paragraphs, lists, and a picture with words
//! beside it.

use crate::art::Image;
use crate::ask::Ask;
use crate::node::*;

/// Room for a picture beside words. (How large it is nobody knows here.)
const ASIDE: f32 = 48.0;
const GAP: f32 = 6.0;

enum Piece<'a> {
    Words(&'a str),
    /// Its name and what else it says.
    Tag(&'a str, &'a str),
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut all = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let Some(end) = rest[at..].find('>') else { break };
        all.push(Piece::Words(&rest[..at]));
        let tag = &rest[at + 1..at + end];
        let (name, more) = tag.split_at(tag.find([' ', '=']).unwrap_or(tag.len()));
        all.push(Piece::Tag(name, more));
        rest = &rest[at + end + 1..];
    }
    all.push(Piece::Words(rest));
    all
}

/// Of a tag: `src=images/a.png`, `align=center`.
fn value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!("{name}="))?;
    tag[at + name.len() + 1..].split_whitespace().next().map(|v| v.trim_matches('"'))
}

struct Reader<'a> {
    ask: Option<&'a Ask<'a>>,
    all: std::vec::IntoIter<Piece<'a>>,
    line: String,
    heading: bool,
    align: f32,
}

impl Reader<'_> {
    /// The paragraph ends here.
    fn end(&mut self, out: &mut Vec<Node>, width: f32) {
        let words = std::mem::take(&mut self.line).split_whitespace().collect::<Vec<_>>().join(" ");
        let heading = std::mem::take(&mut self.heading);
        if !words.is_empty() {
            let node = wrapped(words, width).aligned(self.align);
            let node = if heading { node.px(15.0).color(YELLOW) } else { node };
            out.push(if self.align > 0.0 { node.wide() } else { node });
        }
    }

    fn image(&self, tag: &str) -> Option<Image> {
        if let Some(name) = value(tag, "object") {
            return self.ask?.portrait(name);
        }
        let path = value(tag, "src")?;
        Some(match path.strip_prefix("map:") {
            Some(own) => Image::file(format!("{}/{own}", self.ask?.folder)),
            None => Image::file(path),
        })
    }

    /// What is in a part, up to its end.
    fn part(&mut self, width: f32) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        // what stands at the left of the rest, and the rest
        let (mut left, mut rest): (Vec<Node>, Vec<Node>) = (Vec::new(), Vec::new());
        let mut room = width;
        while let Some(piece) = self.all.next() {
            let to = if left.is_empty() { &mut out } else { &mut rest };
            match piece {
                Piece::Words(words) => self.line.push_str(words),
                Piece::Tag("p", more) => {
                    self.end(to, room);
                    self.heading = more.contains("heading");
                    self.align = if more.contains("align=center") { 0.5 } else { 0.0 };
                }
                Piece::Tag("/p" | "br" | "vspace", _) => self.end(to, room),
                Piece::Tag("img", more) => {
                    if let Some(image) = self.image(more) {
                        self.end(to, room);
                        to.push(picture(image));
                    }
                }
                Piece::Tag("space", _) => self.line.push(' '),
                Piece::Tag("div", more) => {
                    self.end(to, room);
                    let aside = more.contains("float=") || !more.contains("width=");
                    let inner = self.part(room);
                    if aside {
                        let pictures = inner.iter().any(|n| matches!(n.kind, Kind::Picture { .. }));
                        if !inner.is_empty() {
                            room -= if pictures { ASIDE } else { 14.0 };
                            left.push(column(0.0, inner));
                        }
                    } else if left.is_empty() {
                        out.extend(inner);
                    } else {
                        rest.extend(inner);
                        out.push(beside(&mut left, &mut rest));
                        room = width;
                    }
                }
                Piece::Tag("/div", _) => break,
                Piece::Tag(name, more) => self.heading |= name == "font" && more.contains("heading"),
            }
        }
        let to = if left.is_empty() { &mut out } else { &mut rest };
        self.end(to, room);
        if !left.is_empty() {
            out.push(beside(&mut left, &mut rest));
        }
        out
    }
}

fn beside(left: &mut Vec<Node>, rest: &mut Vec<Node>) -> Node {
    let mut all = std::mem::take(left);
    all.push(column(GAP, std::mem::take(rest)));
    row(GAP, all)
}

/// `ask`: for pictures.
pub fn rich(ask: Option<&Ask>, words: &str, width: f32) -> Node {
    let mut reader = Reader { ask, all: pieces(words).into_iter(), line: String::new(), heading: false, align: 0.0 };
    let mut all = Vec::new();
    // (an end too many ends nothing)
    while reader.all.len() > 0 {
        all.append(&mut reader.part(width));
    }
    column(GAP, all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(n: &Node, out: &mut Vec<String>) {
        match &n.kind {
            Kind::Text { lines, .. } => out.push(lines.join(" ")),
            Kind::Row(_) => {
                let mut all = Vec::new();
                n.children.iter().for_each(|c| words(c, &mut all));
                out.push(format!("[{}]", all.join("|")));
            }
            Kind::Picture { image: Image::File(path), .. } => out.push(format!("({path})")),
            _ => n.children.iter().for_each(|c| words(c, out)),
        }
    }

    fn read(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        words(&rich(None, text, 300.0), &mut out);
        out
    }

    #[test]
    fn paragraphs_and_lists() {
        assert_eq!(read("<rt><p style=wui_heading_1>One</p><p>two <font bold=1>three</font></p></rt>"), ["One", "two three"]);
        assert_eq!(read("<div><p>•</p></div><div><p><space gap=6></p></div><div width=*><p>first<vspace gap=6></p></div><p>on</p>"), ["[•|first]", "on"]);
        assert_eq!(read("<div width=100%><div float=left padding_r=6><p><img src=images/a.png></p></div><p>words</p></div><p>on</p>"), ["[(images/a.png)|words]", "on"]);
        assert_eq!(read("a</div>b"), ["a", "b"]);
    }
}
