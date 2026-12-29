//! The kerning groups and pairs of a master.

use std::collections::BTreeSet;

use crate::edits::{block, deeper, space_inside, Edits};
use crate::json::{quoted, Node};
use crate::read::{masters, strings};
use crate::space::number;
use crate::{Error, Group, Kerning};

const GROUPS: &str = "kerningClasses";
const PAIRS: &str = "pairs";

pub(crate) fn read(master: &Node) -> Result<Kerning, Error> {
    let Some(kerning) = master.get("kerning") else { return Ok(Kerning::default()) };
    let mut out = Kerning { groups: kerning.list(GROUPS).iter().map(group).collect(), ..Kerning::default() };
    for (first, row) in rows(kerning) {
        for (second, held) in row.entries() {
            out.pairs.insert((first.clone(), second.clone()), value(held)?);
        }
    }
    Ok(out)
}

fn rows(kerning: &Node) -> &[(String, Node)] {
    kerning.get(PAIRS).map_or(&[], Node::entries)
}

fn group(node: &Node) -> Group {
    Group {
        name: node.text("name").unwrap_or_default().to_owned(),
        is_first: node.is_true("1st"),
        is_second: node.is_true("2nd"),
        glyphs: strings(node, "names"),
    }
}

/// A value is text, and what follows a semicolon is not part of the number.
fn value(node: &Node) -> Result<f64, Error> {
    let number = match node.as_str() {
        Some(text) => text.split(';').next().unwrap_or_default().trim().parse().ok(),
        None => node.as_number(),
    };
    let number = number.filter(|number: &f64| number.is_finite());
    number.ok_or_else(|| Error::Malformed("a kerning value is not a number".into()))
}

pub(crate) fn edits(text: &str, root: &Node, master: &str, new: &Kerning) -> Result<Edits, Error> {
    if new.pairs.values().any(|value| !value.is_finite()) {
        return Err(Error::NotFinite);
    }
    let unknown = || Error::UnknownMaster(master.to_owned());
    let font = root.get("font").ok_or_else(unknown)?;
    let master = masters(font).find(|node| node.text("name") == Some(master)).ok_or_else(unknown)?;
    let old = read(master)?;

    let mut edits = Edits::default();
    let has_new_groups = old.groups != new.groups;
    let has_new_pairs = old.pairs != new.pairs;
    let outer = space_inside(text, master);
    let space = deeper(outer);
    let held = master.get("kerning");
    let mut parts = Vec::new();
    if has_new_groups {
        parts.push((GROUPS, written_groups(text, held, new, &space)));
    }
    if has_new_pairs {
        parts.push((PAIRS, written_pairs(text, held, new, &space)?));
    }
    // FontLab leaves an empty object in a master without kerning:
    match held.filter(|held| !held.entries().is_empty()) {
        Some(held) => parts.into_iter().for_each(|(key, part)| edits.set(text, held, key, part)),
        None if parts.is_empty() => {}
        None => {
            let entries: Vec<String> = parts.iter().map(|(key, part)| format!("{}:{part}", quoted(key))).collect();
            edits.set(text, master, "kerning", block(['{', '}'], &entries, outer, &space));
        }
    }
    Ok(edits)
}

fn written_groups(text: &str, held: Option<&Node>, new: &Kerning, outer: &str) -> String {
    let space = deeper(outer);
    let inner = deeper(&space);
    let names = |group: &Group| {
        let names: Vec<String> = group.glyphs.iter().map(|name| quoted(name)).collect();
        block(['[', ']'], &names, &inner, &deeper(&inner))
    };
    let written = |new: &Group| {
        let nodes = held.map_or(&[][..], |held| held.list(GROUPS));
        let same = |node: &&Node| {
            let old = group(node);
            (&old.name, old.is_first, old.is_second) == (&new.name, new.is_first, new.is_second)
        };
        if let Some(node) = nodes.iter().find(same) {
            let mut edits = Edits::default();
            if group(node).glyphs != new.glyphs {
                edits.set(text, node, "names", names(new));
            }
            return edits.apply_within(text, node.span.clone());
        }
        let mut entries = vec![format!("\"name\":{}", quoted(&new.name))];
        entries.extend(new.is_first.then(|| "\"1st\":true".to_owned()));
        entries.extend(new.is_second.then(|| "\"2nd\":true".to_owned()));
        entries.push(format!("\"names\":{}", names(new)));
        block(['{', '}'], &entries, &space, &inner)
    };
    let groups: Vec<String> = new.groups.iter().map(written).collect();
    block(['[', ']'], &groups, outer, &space)
}

/// The rows in the order of the file, then the new ones.
fn written_pairs(text: &str, held: Option<&Node>, new: &Kerning, outer: &str) -> Result<String, Error> {
    let space = deeper(outer);
    let inner = deeper(&space);
    let held = held.map_or(&[][..], rows);
    let mut firsts: Vec<&str> = held.iter().map(|(first, _)| first.as_str()).collect();
    let known: BTreeSet<&str> = firsts.iter().copied().collect();
    let mut added: Vec<&str> = new.pairs.keys().map(|(first, _)| first.as_str()).filter(|first| !known.contains(first)).collect();
    added.dedup();
    firsts.extend(added);

    let mut entries = Vec::new();
    for first in firsts {
        let row = held.iter().find(|(name, _)| name == first).map_or(&[][..], |(_, row)| row.entries());
        let mut written = Vec::new();
        for (second, node) in row {
            let Some(wanted) = new.pairs.get(&(first.to_owned(), second.clone())) else { continue };
            let value = match value(node)? == *wanted {
                true => text[node.span.clone()].to_owned(),
                false => quoted(&number(*wanted)),
            };
            written.push(format!("{}:{value}", quoted(second)));
        }
        let start = (first.to_owned(), String::new());
        for ((_, second), value) in new.pairs.range(start..).take_while(|((each, _), _)| each == first) {
            if !row.iter().any(|(name, _)| name == second) {
                written.push(format!("{}:{}", quoted(second), quoted(&number(*value))));
            }
        }
        if !written.is_empty() {
            entries.push(format!("{}:{}", quoted(first), block(['{', '}'], &written, &space, &inner)));
        }
    }
    Ok(block(['{', '}'], &entries, outer, &space))
}
