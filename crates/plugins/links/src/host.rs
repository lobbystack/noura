//! The host calls the Links page makes, behind a trait so its tests can
//! answer them and count them.

use plugin_sdk::{
    Error, TextRange, links, navigation,
    workspace::{self, Backlink, MentioningFile, OutgoingLink},
};

/// What the Links page asks Noura.
pub(crate) trait Host {
    /// The file you're looking at.
    fn active_file(&self) -> Result<Option<String>, Error>;
    fn backlinks(&self, path: &str) -> Result<Vec<Backlink>, Error>;
    fn outgoing_links(&self, path: &str) -> Result<Vec<OutgoingLink>, Error>;
    /// Reads up to 1,000 files, so the page asks only while its section
    /// is open.
    fn unlinked_mentions(&self, path: &str) -> Result<Vec<MentioningFile>, Error>;
    /// Turn a mention into a link, and return the file's new revision.
    fn link_mention(
        &self,
        source: &str,
        range: TextRange,
        revision: &str,
        target: &str,
    ) -> Result<String, Error>;
    /// Open a file, with `range` selected in a note.
    fn open_file(&self, path: &str, range: Option<TextRange>) -> Result<(), Error>;
}

/// Noura, through the plugin's imports.
pub(crate) struct Noura;

impl Host for Noura {
    fn active_file(&self) -> Result<Option<String>, Error> {
        workspace::active_file()
    }

    fn backlinks(&self, path: &str) -> Result<Vec<Backlink>, Error> {
        workspace::backlinks(path)
    }

    fn outgoing_links(&self, path: &str) -> Result<Vec<OutgoingLink>, Error> {
        workspace::outgoing_links(path)
    }

    fn unlinked_mentions(&self, path: &str) -> Result<Vec<MentioningFile>, Error> {
        workspace::unlinked_mentions(path)
    }

    fn link_mention(
        &self,
        source: &str,
        range: TextRange,
        revision: &str,
        target: &str,
    ) -> Result<String, Error> {
        links::link_mention(source, range, revision, target)
    }

    fn open_file(&self, path: &str, range: Option<TextRange>) -> Result<(), Error> {
        // As a click on a link in a note opens its target.
        navigation::open_file(path, range, navigation::Placement::Preview)
    }
}
