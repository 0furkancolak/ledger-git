//! Reads which branches and tags point to a commit.

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefKind {
    /// The branch that is checked out, or the commit itself without one.
    Current,
    Branch,
    RemoteBranch,
    Tag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefLabel {
    pub kind: RefKind,
    pub name: String,
}

/// `decoration` is what git prints, such as `HEAD -> main, tag: v1, origin/main`. Names cannot
/// contain spaces. A remote branch is told from a local one by `is_remote`.
pub fn ref_labels(decoration: &str, is_remote: impl Fn(&str) -> bool) -> Vec<RefLabel> {
    let label = |text: &str| {
        let (kind, name) = if let Some(name) = text.strip_prefix("HEAD -> ") {
            (RefKind::Current, name)
        } else if let Some(name) = text.strip_prefix("tag: ") {
            (RefKind::Tag, name)
        } else if text == "HEAD" {
            (RefKind::Current, text)
        } else if is_remote(text) {
            (RefKind::RemoteBranch, text)
        } else {
            (RefKind::Branch, text)
        };
        RefLabel { kind, name: name.to_owned() }
    };
    decoration.split(", ").filter(|text| !text.is_empty()).map(label).collect()
}
