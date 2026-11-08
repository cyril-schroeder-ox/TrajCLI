//! Bounded, local selection completion; never runs a query or guesses a value.
use std::collections::BTreeMap;
pub type Values = BTreeMap<String, Vec<String>>;
pub const KEYWORDS: &[&str] = &[
    "all",
    "protein",
    "nucleic",
    "water",
    "backbone",
    "nucleicbackbone",
    "atomnr",
    "bynum",
    "index",
    "resnr",
    "resnum",
    "resid",
    "resname",
    "chainID",
    "segid",
    "name",
    "element",
    "type",
    "mass",
    "charge",
    "moltype",
    "and",
    "or",
    "not",
    "within",
    "around",
    "byres",
    "same",
    "residue",
    "as",
];
pub const REFERENCE: &[&str] = &[
    "Atom: atomnr/bynum (1-based), index (0-based), name, element",
    "Residue: resid (topology ID), resnr/resnum (canonical number), resname",
    "Molecule: chainID, segid, moltype; presets: protein, nucleic, water",
    "Combine: and / or / not / ( ); distances: within / around (Å, nm)",
];
fn token_start(text: &str) -> usize {
    text.char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace() || "()".contains(*c))
        .map_or(0, |(i, c)| i + c.len_utf8())
}
pub fn candidates(text: &str, values: &Values) -> Vec<String> {
    let start = token_start(text);
    let prefix = &text[start..];
    let before: Vec<_> = text[..start]
        .split(|c: char| c.is_whitespace() || "()".contains(c))
        .filter(|s| !s.is_empty())
        .collect();
    let last = before.last().copied().unwrap_or("");
    // After a selector, offer only actual topology values and logical operators.
    // Numeric IDs are deliberately never fabricated or expanded into huge lists.
    let selector = before
        .iter()
        .rev()
        .take_while(|t| !matches!(**t, "and" | "or" | "not") && !t.contains('('))
        .find(|t| values.contains_key(**t));
    let numeric = matches!(last, "atomnr" | "bynum" | "index");
    let source: Vec<String> = if numeric {
        Vec::new()
    } else if let Some(key) = selector {
        let mut values = values[*key].clone();
        if before.last() != Some(key) {
            values.extend(["and".into(), "or".into()]);
        }
        values
    } else {
        KEYWORDS.iter().map(|s| (*s).to_owned()).collect()
    };
    let mut matches: Vec<_> = source
        .into_iter()
        .filter(|s| s.starts_with(prefix))
        .collect();
    matches.sort();
    matches.dedup();
    matches
}
pub fn complete(text: &mut String, values: &Values) {
    let choices = candidates(text, values);
    let Some(first) = choices.first() else {
        return;
    };
    let mut common = first.clone();
    for choice in &choices[1..] {
        let bytes = common
            .chars()
            .zip(choice.chars())
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum();
        common.truncate(bytes);
    }
    let start = token_start(text);
    if common.len() > text.len() - start {
        text.truncate(start);
        text.push_str(&common);
    }
    if choices.len() == 1 {
        text.push(' ');
    }
}
pub fn hint(text: &str, values: &Values) -> String {
    let choices = candidates(text, values);
    let suffix = if choices.len() > 8 { " …" } else { "" };
    format!(
        "Matches: {}{suffix}",
        choices
            .iter()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .join("  ")
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completion_extends_only_a_conclusive_prefix_and_uses_real_values() {
        let values = Values::from([
            ("resname".into(), vec!["ALA".into(), "ARG".into()]),
            ("chainID".into(), vec!["PROA".into(), "PROB".into()]),
        ]);
        let mut text = "res".to_string();
        complete(&mut text, &values);
        assert_eq!(text, "res");
        text = "chai".into();
        complete(&mut text, &values);
        assert_eq!(text, "chainID ");
        text.push('P');
        complete(&mut text, &values);
        assert_eq!(text, "chainID PRO");
        text.push('A');
        complete(&mut text, &values);
        assert_eq!(text, "chainID PROA ");
        text = "resname AL".into();
        complete(&mut text, &values);
        assert_eq!(text, "resname ALA ");
        text = "atomnr 12".into();
        complete(&mut text, &values);
        assert_eq!(text, "atomnr 12");
    }
}
