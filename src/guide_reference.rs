//! One bundled catalogue for the complete in-app and Markdown references.
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Catalogue {
    pub shortcuts: Vec<ShortcutSection>,
    pub features: Vec<FeatureSection>,
}
#[derive(Deserialize)]
pub struct ShortcutSection {
    pub title: String,
    pub entries: Vec<Shortcut>,
}
#[derive(Deserialize)]
pub struct Shortcut {
    pub action: Option<String>,
    pub key: String,
    #[cfg(test)]
    pub swiss: Option<String>,
    pub description: String,
}
#[derive(Deserialize)]
pub struct FeatureSection {
    pub title: String,
    #[cfg(test)]
    pub guide: String,
    pub entries: Vec<Feature>,
}
#[derive(Deserialize)]
pub struct Feature {
    pub name: String,
    pub description: String,
}
pub fn catalogue() -> &'static Catalogue {
    static CATALOGUE: LazyLock<Catalogue> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../assets/guide-reference.json"))
            .expect("validated bundled guide catalogue")
    });
    &CATALOGUE
}
impl Shortcut {
    pub fn binding<'a>(&'a self, bindings: &'a crate::keybindings::KeyBindings) -> &'a str {
        let key = self
            .action
            .as_ref()
            .map_or(self.key.as_str(), |a| bindings.label(a));
        if key.is_empty() { "Unbound" } else { key }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn feature_index_links_resolve_and_titles_are_unique() {
        let mut titles = std::collections::HashSet::new();
        for section in &super::catalogue().features {
            assert!(titles.insert(&section.title));
            let path = section.guide.split('#').next().unwrap();
            assert!(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("docs")
                    .join(path)
                    .is_file(),
                "{}",
                section.guide
            );
            assert!(!section.entries.is_empty());
        }
    }
}
