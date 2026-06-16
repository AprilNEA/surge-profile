//! Document → text. Rendering is lossless for unmodified profiles.

use core::fmt;

use crate::document::{Item, Profile, Section};

impl fmt::Display for Profile {
    /// Render the profile back to text. For a profile produced by
    /// [`Profile::parse`](crate::Profile::parse) and not subsequently mutated,
    /// this reproduces the input byte-for-byte.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.bom {
            f.write_str("\u{feff}")?;
        }
        for item in &self.preamble {
            render_item(item, f)?;
        }
        for section in &self.sections {
            render_section(section, f)?;
        }
        Ok(())
    }
}

fn render_section(section: &Section, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&section.header_raw)?;
    f.write_str(section.header_eol.as_str())?;
    for item in &section.items {
        render_item(item, f)?;
    }
    Ok(())
}

fn render_item(item: &Item, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match item {
        Item::Blank { raw, eol }
        | Item::Comment { raw, eol }
        | Item::Directive { raw, eol, .. } => {
            f.write_str(raw)?;
            f.write_str(eol.as_str())?;
        }
        Item::Entry(entry) => {
            f.write_str(&entry.raw)?;
            f.write_str(entry.eol.as_str())?;
        }
    }
    Ok(())
}
