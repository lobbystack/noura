//! The one question about who reads what (docs/workspace-format/sync-v2.md
//! §9): whether a file on its way to a domain holds text of another one
//! that someone there can't read. [`WorkspaceSync::gains`] answers it from
//! everything this device knows. The rules in [`super::cleared`] ask it for
//! a file, a note's document and a move, and what the screen says about a
//! waiting move comes from it too.

use std::collections::BTreeSet;

use local_core::{Source, WaitingText};
use sync_protocol::matching::domain_of;
use sync_protocol::types::Id;

use super::WorkspaceSync;
use super::capture::Found;

/// The text of other domains in a file that someone in its new domain can't
/// read yet.
#[derive(Debug)]
pub(super) struct Gains {
    to: Option<Id>,
    /// Where the text came from, in hex, with who gains it: the file's own
    /// domain first.
    from: Vec<(String, BTreeSet<Id>)>,
    /// What a mark or the list of typed words says of it.
    text: WaitingText,
    /// Whether this device knows the members.
    knows: bool,
}

/// What a question about a file said. A yes covers this and nothing else:
/// text of one folder that this device knew of, for these people.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    to: Option<Id>,
    from: String,
    text: WaitingText,
    /// Everyone who would newly read some of the file, or `None` before
    /// this device knows the members.
    people: Option<BTreeSet<Id>>,
}

impl Shown {
    /// What a question about a whole folder says of each of its files: how
    /// the readers of `to` gain from those of the domain `from`.
    pub(super) fn folder(from: Id, to: Option<Id>, people: BTreeSet<Id>) -> Self {
        Self {
            to,
            from: from.to_hex(),
            text: WaitingText::default(),
            people: Some(people),
        }
    }

    /// A mark of all this says. A client that draws the question elsewhere
    /// hands it back with the answer, which then covers this and nothing
    /// else.
    pub fn mark(&self) -> String {
        mark(self)
    }

    /// How many people would newly read the file, or 0 when that isn't
    /// known yet.
    pub fn people(&self) -> usize {
        self.people.as_ref().map_or(0, BTreeSet::len)
    }

    /// A question about a file that `to` would read.
    #[cfg(feature = "test-hooks")]
    pub fn to_for_testing(to: Id) -> Self {
        Self::held(Some(to), WaitingText::default())
    }

    /// Whether only a list that doesn't read asks.
    pub(super) fn only_unread(&self) -> bool {
        self.text.unread && self.from.is_empty()
    }

    pub(super) fn text(&self) -> &WaitingText {
        &self.text
    }

    /// What the question about a file that waits where it is says, which
    /// counts nobody: `text`, for the readers of `to`.
    fn held(to: Option<Id>, text: WaitingText) -> Self {
        Self {
            to,
            text,
            ..Self::default()
        }
    }

    /// Whether a yes to this is one to `asks` too, whose text `gain` would
    /// newly read.
    fn covers(&self, asks: &Self, gain: &BTreeSet<Id>) -> bool {
        self.to == asks.to
            && self.from == asks.from
            && self.text.covers(&asks.text)
            && self
                .people
                .as_ref()
                .is_none_or(|known| gain.is_subset(known))
    }
}

/// A mark of what a question says, which another one doesn't share.
pub(crate) fn mark(says: &impl std::fmt::Debug) -> String {
    blake3::hash(format!("{says:?}").as_bytes())
        .to_hex()
        .to_string()
}

impl Gains {
    /// Whether nobody gains, so the file needs no answer.
    pub(super) fn is_empty(&self) -> bool {
        self.from.is_empty()
    }

    /// Whether only a list that doesn't read says so.
    pub(super) fn only_unread(&self) -> bool {
        self.text.unread && self.from.iter().all(|(from, _)| from.is_empty())
    }

    /// The domains whose text somebody gains.
    pub(super) fn folders(&self) -> impl Iterator<Item = Id> {
        self.from.iter().filter_map(|(from, _)| Id::from_hex(from))
    }

    /// The next question that `answers` leave open.
    pub(super) fn question(&self, answers: &[Shown]) -> Option<Shown> {
        let mut open = self.questions().zip(&self.from);
        let open = open.find(|(asks, (_, gain))| !answers.iter().any(|a| a.covers(asks, gain)));
        open.map(|(asks, _)| asks)
    }

    /// Every question about the file: each is about the text of one folder,
    /// since that is what a question names, and counts everyone who gains.
    pub(super) fn questions(&self) -> impl Iterator<Item = Shown> {
        let people: BTreeSet<Id> = self
            .from
            .iter()
            .flat_map(|(_, gain)| gain)
            .copied()
            .collect();
        self.from.iter().enumerate().map(move |(at, (from, _))| {
            let mut text = self.text.clone();
            text.retain(|source| source.domain == *from);
            // A list that doesn't read names no folder.
            text.unread &= at == 0;
            Shown {
                to: self.to,
                from: from.clone(),
                text,
                people: self.knows.then(|| people.clone()),
            }
        })
    }
}

impl WorkspaceSync {
    /// What the file at `path` holds that the readers of `to` can't read
    /// yet: the text of the domain that `rid` belongs to, of the one its
    /// bytes or its place tie it to, and of each folder that a run read or
    /// that you typed it in. `found` is the file as read, if it was.
    pub(super) fn gains(
        &self,
        rid: Option<&Id>,
        path: &str,
        found: Option<&Found>,
        to: Option<Id>,
    ) -> Gains {
        let mut from: Vec<(String, BTreeSet<Id>)> = Vec::new();
        let mut add = |name: String, gain: BTreeSet<Id>| match from
            .iter_mut()
            .find(|(known, _)| *known == name)
        {
            Some((_, people)) => people.extend(gain),
            None => from.push((name, gain)),
        };
        let own = rid.map(|rid| self.object_domain(rid));
        let own = own.filter(|own| self.reaches_more(*own, to));
        let hidden = found.and_then(|found| self.left_narrower(rid, found, to));
        for domain in own.into_iter().chain(hidden) {
            let name = self.domain_id(domain).to_hex();
            add(name, self.people_gained(domain, to));
        }
        let mut text = self.engine.synced_waiting(path);
        let local = self.engine.sync_local_path(path);
        text.retain(|source| self.text_reaches_more(source, &local, to));
        for source in text.typed.iter().chain(&text.read) {
            let gain = match Id::from_hex(&source.domain) {
                Some(domain) => self.people_gained(Some(domain), to),
                // A mark that can't be read names no folder.
                None => self.reading_accounts(to),
            };
            add(source.domain.clone(), gain);
        }
        if text.unread {
            let any = self.state.roots.iter().map(|root| Some(root.domain));
            let any: Vec<_> = any.filter(|any| self.reaches_more(*any, to)).collect();
            text.unread = !any.is_empty();
            if text.unread {
                let gain = any.into_iter().flat_map(|any| self.people_gained(any, to));
                let gain = gain.collect();
                // The first question says so.
                match from.first_mut() {
                    Some((_, people)) => people.extend(gain),
                    None => from.push((String::new(), gain)),
                }
            }
        }
        Gains {
            to,
            from,
            text,
            knows: self.remote.is_some(),
        }
    }

    /// Whether someone who reads the file at `local`, on its way to `to`,
    /// can't read `source`. The files on disk and the policy both have a
    /// say.
    fn text_reaches_more(&self, source: &Source, local: &str, to: Option<Id>) -> bool {
        let domain = Id::from_hex(&source.domain);
        self.engine.reaches_more(source, local)
            || domain.is_none_or(|domain| self.reaches_more(Some(domain), to))
    }

    /// What the question about the held version `rid` says.
    pub fn held_shown(&self, rid: &Id) -> Shown {
        let held = self.state.held.get(rid);
        held.map_or_else(Shown::default, |held| {
            let to = domain_of(&held.path, &self.state.roots);
            Shown::held(to, self.engine.synced_waiting(&held.path))
        })
    }

    /// Whether a yes to the question about `rid`, as `shown`, is one to what
    /// its file is now.
    pub(super) fn held_as_shown(&self, rid: &Id, shown: &Shown) -> bool {
        shown.covers(&self.held_shown(rid), &BTreeSet::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: Id = Id([1; 16]);
    const BEN: Id = Id([2; 16]);
    const PAY: Id = Id([3; 16]);
    const TEAM: Id = Id([4; 16]);

    fn read_in(domain: Id) -> WaitingText {
        WaitingText {
            read: vec![Source {
                path: "Key.md".to_owned(),
                domain: domain.to_hex(),
                waits: None,
            }],
            ..WaitingText::default()
        }
    }

    fn gains(to: Option<Id>, from: &[(Id, &[Id])], text: WaitingText) -> Gains {
        let from = from
            .iter()
            .map(|(from, people)| (from.to_hex(), people.iter().copied().collect()));
        Gains {
            to,
            from: from.collect(),
            text,
            knows: true,
        }
    }

    /// Each folder's text asks by itself and counts everyone, and a yes
    /// covers what its question said.
    #[test]
    fn a_yes_covers_its_question_and_nothing_else() {
        let none = WaitingText::default;
        let both = gains(None, &[(PAY, &[ANA]), (TEAM, &[BEN])], read_in(TEAM));
        let first = both.question(&[]).expect("Pay's text");
        assert_eq!(first.people(), 2);
        assert_eq!(first.text(), &none());
        let second = both.question(std::slice::from_ref(&first));
        let second = second.expect("Team's text");
        assert_eq!(second.people(), 2);
        assert_eq!(second.text(), &read_in(TEAM));
        assert_eq!(both.question(&[first, second]), None);

        let asked = gains(None, &[(PAY, &[ANA])], none());
        let yes = [asked.question(&[]).expect("it asks")];
        assert_eq!(asked.question(&yes), None);
        let more = [
            ("more people", gains(None, &[(PAY, &[ANA, BEN])], none())),
            ("another place", gains(Some(TEAM), &[(PAY, &[ANA])], none())),
            ("a run's text", gains(None, &[(PAY, &[ANA])], read_in(PAY))),
            ("another folder", gains(None, &[(TEAM, &[ANA])], none())),
        ];
        for (what, now) in more {
            assert!(now.question(&yes).is_some(), "{what}");
        }
    }
}
