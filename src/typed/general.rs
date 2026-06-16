//! A typed view over the `[General]` section.

use crate::document::{Profile, SectionName};

/// A borrowed key/value view over the `[General]` section.
///
/// Built by [`Profile::general`]. Lookups are case-insensitive on the key;
/// duplicate keys keep all occurrences, with [`GeneralView::get`] returning the
/// first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GeneralView<'a> {
    entries: Vec<(&'a str, &'a str)>,
}

impl<'a> GeneralView<'a> {
    pub(crate) fn from_profile(profile: &'a Profile) -> Self {
        let mut entries = Vec::new();
        for section in profile.sections_named(&SectionName::General) {
            for entry in section.entries() {
                if let Some(key) = entry.key.as_deref() {
                    entries.push((key, entry.value.as_str()));
                }
            }
        }
        GeneralView { entries }
    }

    /// Get the first value for `key` (case-insensitive).
    pub fn get(&self, key: &str) -> Option<&'a str> {
        self.entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| *v)
    }

    /// Whether the section contains `key` (case-insensitive).
    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Number of key/value entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the view is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterate over all `(key, value)` pairs in source order.
    pub fn iter(&self) -> impl Iterator<Item = (&'a str, &'a str)> + '_ {
        self.entries.iter().copied()
    }

    /// Iterate over the keys in source order.
    pub fn keys(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.entries.iter().map(|(k, _)| *k)
    }

    /// Iterate over the values in source order.
    pub fn values(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.entries.iter().map(|(_, v)| *v)
    }
}

impl<'a> IntoIterator for GeneralView<'a> {
    type Item = (&'a str, &'a str);
    type IntoIter = std::vec::IntoIter<(&'a str, &'a str)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<'a, 'b> IntoIterator for &'b GeneralView<'a> {
    type Item = (&'a str, &'a str);
    type IntoIter = std::iter::Copied<std::slice::Iter<'b, (&'a str, &'a str)>>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter().copied()
    }
}
