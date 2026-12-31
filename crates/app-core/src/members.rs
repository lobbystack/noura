//! The Members section's state (docs/workspace-format/sync-v2.md §8, §11):
//! the workspace's members with their roles, the open invitations with
//! their role and status, and what your role lets you do: invite, copy
//! the link of an invitation this computer sent, revoke, change a role,
//! remove a member, transfer ownership, or leave.
//!
//! [`MembersScreen`] is plain view state that `app-ui` draws, built by
//! [`MembersScreen::of`] from the verified policy and the server's list of
//! invitations, so the rights follow §8's authority table in one place.
//! What you do arrives as a [`MembersAction`] at the [`MembersBackend`]
//! the app runs with. The desktop's
//! [`LiveAccount`](crate::account::live::LiveAccount) carries the actions
//! out with its sync account; without one, [`NoMembers`] says that members
//! need an account.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

pub use sync_protocol::messages::InvitationStatus;
use sync_protocol::policy::{PolicyChain, Snapshot};
pub use sync_protocol::records::{Level, Role};
pub use sync_protocol::types::{Digest, Id};
pub use workspace_format::PERSON_NAME_MAX_CHARS;

use crate::account::fingerprint;
use crate::folder_sync::local_time;
pub use crate::shares::LinkText;
use crate::sync::invitations::WorkspaceInvitation;
use crate::sync::joining::InvitedRequest;
use crate::sync::workspace::WorkspaceSync;
pub use crate::sync::workspace::gains::Shown;

/// What the section says while Noura keeps trying a server it can't reach.
pub const UNREACHABLE: &str = "Can't reach the sync server. Noura keeps trying.";
/// What the section says on a computer without a sync account.
pub const NEEDS_ACCOUNT: &str = "Sign in and turn on sync to invite people.";

/// What the section says while the workspace doesn't sync.
pub const NEEDS_SYNC: &str = "Turn on sync to invite people.";

/// A role's name.
pub fn role_name(role: Role) -> &'static str {
    match role {
        Role::Owner => "Owner",
        Role::Admin => "Admin",
        Role::Editor => "Editor",
        Role::Viewer => "Viewer",
    }
}

/// One member account of the workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberEntry {
    /// The account.
    pub account: Id,
    /// What the list shows: "You" or the account's short ID, with the
    /// role and its devices.
    pub label: String,
    /// Its role.
    pub role: Role,
    /// Whether it's your account.
    pub you: bool,
    /// The roles you may give it instead of its own.
    pub roles: Vec<Role>,
    /// Whether you may remove it.
    pub removable: bool,
    /// Whether you may make it the owner.
    pub transferable: bool,
}

impl MemberEntry {
    /// The member's display name or synthetic label (`"You"` / `"Account <id>"`)
    /// localized in `lang` without ever translating a user-chosen member name.
    pub fn who_in(&self, lang: crate::i18n::Lang) -> String {
        let who = self.label.split(',').next().unwrap_or_default();
        person_label_in(who, &self.account, self.you, lang)
    }

    /// This row's label localized in `lang`, keeping user-chosen member names
    /// verbatim.
    pub fn label_in(&self, lang: crate::i18n::Lang) -> String {
        let who = self.who_in(lang);
        let mut parts = self.label.splitn(3, ", ");
        let _ = parts.next();
        let role = parts.next().unwrap_or_else(|| role_word(self.role));
        let devices = parts.next().unwrap_or_default();
        if devices.is_empty() {
            format!("{who}, {}", lang.message(role))
        } else {
            format!("{who}, {}, {}", lang.message(role), lang.message(devices))
        }
    }
}

/// One open invitation of the workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvitationEntry {
    /// The invitation, which the actions name.
    pub invitation: Id,
    /// What the list shows: the role, the status and the expiry.
    pub label: String,
    /// The role it grants.
    pub role: Role,
    /// Pending, or accepted and waiting for approval.
    pub status: InvitationStatus,
    /// Whether this computer sent it, so it can copy the link again and
    /// approve the new member.
    pub sent_here: bool,
    /// Set when the account that accepted it was a member before: once
    /// approved, it can read what members wrote while it was away (§9).
    pub returning: Option<String>,
}

/// An invited device that waits for this computer's approval (§10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberRequest {
    /// The request's commitment, which the action names.
    pub commit: Digest,
    /// What the row says.
    pub label: String,
    /// The device's fingerprint.
    pub fingerprint: String,
    /// Set when the account was a member before (§9).
    pub returning: Option<String>,
}

/// An approval in progress on this computer (§10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberApproval {
    /// The new device's fingerprint.
    pub fingerprint: String,
    /// The approval code once the new device revealed its nonce.
    pub code: Option<String>,
    /// Set when the account was a member before (§9).
    pub returning: Option<String>,
}

/// An account on a restricted folder's access list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderGrant {
    /// The account.
    pub account: Id,
    /// What the list shows.
    pub label: String,
    /// Whether you may take it off the list.
    pub removable: bool,
    /// Whether you may hand the folder to it and take yourself off.
    pub may_hand_off: bool,
}

impl FolderGrant {
    /// The grantee's display name or synthetic label localized in `lang`
    /// without ever translating a user-chosen member name.
    pub fn who_in(&self, lang: crate::i18n::Lang) -> String {
        let who = self.label.split(',').next().unwrap_or_default();
        person_label_in(who, &self.account, who == "You", lang)
    }

    /// This grant's label localized in `lang`, keeping user-chosen member names
    /// verbatim.
    pub fn label_in(&self, lang: crate::i18n::Lang) -> String {
        let Some((who, level)) = self.label.split_once(", ") else {
            return person_label_in(&self.label, &self.account, self.label == "You", lang);
        };
        let who = person_label_in(who, &self.account, who == "You", lang);
        format!("{who}, {}", lang.message(level))
    }
}

/// A member you may give access to a restricted folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderCandidate {
    /// The account.
    pub account: Id,
    /// What the list shows.
    pub label: String,
    /// Set when the account had access before: it can read what people
    /// wrote there while it was away (§9).
    pub returning: Option<String>,
}

impl FolderCandidate {
    /// This candidate's label localized in `lang`, keeping user-chosen member
    /// names verbatim.
    pub fn label_in(&self, lang: crate::i18n::Lang) -> String {
        person_label_in(&self.label, &self.account, self.label == "You", lang)
    }
}

/// One restricted folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderEntry {
    /// The domain.
    pub domain: Id,
    /// The folder's path, when this device knows it.
    pub label: String,
    /// Who reads it.
    pub grants: Vec<FolderGrant>,
    /// Who you may give access.
    pub candidates: Vec<FolderCandidate>,
    /// Whether you may delete the restriction.
    pub deletable: bool,
}

impl FolderEntry {
    /// The folder's path verbatim, or the localized fallback when this device
    /// doesn't know its path yet. A user-named folder (even one matching a UI
    /// label like `"General"` or `"Editor"`) is never translated.
    pub fn label_in(&self, lang: crate::i18n::Lang) -> std::borrow::Cow<'_, str> {
        if self.label == format!("Restricted folder {}", short(&self.domain)) {
            lang.message(&self.label)
        } else {
            std::borrow::Cow::Borrowed(&self.label)
        }
    }
}

/// A file that waits for you before it reaches more people (§9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveEntry {
    /// The object.
    pub rid: Id,
    /// Where the file sits.
    pub path: String,
    /// How many people would newly see it, or 0 when that isn't known yet.
    pub people: usize,
    /// What this says, which your answer covers and nothing else.
    pub shown: Shown,
}

impl MoveEntry {
    /// What the row says.
    pub fn line(&self, lang: crate::i18n::Lang) -> String {
        use crate::i18n::Lang;
        let path = &self.path;
        match (lang, self.people) {
            (Lang::En, 0) => format!(
                "{path} seems to come from a restricted folder. Moving it may show it to more people."
            ),
            (Lang::Fr, 0) => format!(
                "{path} semble venir d\u{2019}un dossier restreint. Si vous le déplacez, plus de personnes pourraient le voir."
            ),
            (Lang::Es, 0) => format!(
                "{path} parece venir de una carpeta restringida. Si lo mueves, es posible que lo vean más personas."
            ),
            (Lang::En, 1) => format!(
                "{path} seems to come from a restricted folder. Moving it shows it to 1 more person."
            ),
            (Lang::En, n) => format!(
                "{path} seems to come from a restricted folder. Moving it shows it to {n} more people."
            ),
            (Lang::Fr, 1) => format!(
                "{path} semble venir d\u{2019}un dossier restreint. Si vous le déplacez, 1 personne de plus le verra."
            ),
            (Lang::Fr, n) => format!(
                "{path} semble venir d\u{2019}un dossier restreint. Si vous le déplacez, {n} personnes de plus le verront."
            ),
            (Lang::Es, 1) => format!(
                "{path} parece venir de una carpeta restringida. Si lo mueves, lo verá 1 persona más."
            ),
            (Lang::Es, n) => format!(
                "{path} parece venir de una carpeta restringida. Si lo mueves, lo verán {n} personas más."
            ),
        }
    }
}

/// A held folder, whose files wait for you (§9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldEntry {
    /// The folder.
    pub folder: String,
    /// What the row says.
    pub label: String,
    /// The accounts it counts.
    pub people: BTreeSet<Id>,
}

impl HeldEntry {
    /// A mark of the people it counts, as [`Shown::mark`] is one of a file's
    /// question.
    pub fn mark(&self) -> String {
        crate::sync::workspace::gains::mark(&self.people)
    }
}

/// What the Members section shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MembersScreen {
    /// Why this computer can't manage members, such as when it has no
    /// sync account. The section then shows only this.
    pub unavailable: Option<String>,
    /// Your role.
    pub you: Option<Role>,
    /// The name the other members see beside your cursor, when you may
    /// write files and so may give one.
    pub your_name: Option<String>,
    /// The members, you first.
    pub members: Vec<MemberEntry>,
    /// The open invitations, which owners and admins see.
    pub invitations: Vec<InvitationEntry>,
    /// The invited devices that wait for this computer's approval.
    pub requests: Vec<MemberRequest>,
    /// The approval in progress on this computer.
    pub approval: Option<MemberApproval>,
    /// The roles you may invite people with.
    pub invite_roles: Vec<Role>,
    /// Whether you may leave the workspace; the owner transfers ownership
    /// first.
    pub may_leave: bool,
    /// Whether you may restrict a folder.
    pub may_restrict: bool,
    /// The restricted folders you read or manage.
    pub folders: Vec<FolderEntry>,
    /// The files that would reach more people, waiting for you.
    pub moves: Vec<MoveEntry>,
    /// The held folders.
    pub held: Vec<HeldEntry>,
    /// The warning about files you moved into a restricted folder.
    pub moved_in: Option<String>,
    /// A link to put on the clipboard, which the window copies once.
    pub copy: Option<LinkText>,
    /// What the last action did.
    pub notice: Option<String>,
    /// What went wrong last.
    pub problem: Option<String>,
    /// Whether an action is running.
    pub busy: bool,
}

fn short(id: &Id) -> String {
    id.to_hex().chars().take(8).collect()
}

/// Localizes only Noura's synthetic account labels (`"You"` and `"Account <short>"`);
/// any user-chosen member name stays verbatim.
fn person_label_in(who: &str, account: &Id, is_you: bool, lang: crate::i18n::Lang) -> String {
    if is_you && who == "You" {
        lang.pick("You", "Vous", "Tú").to_owned()
    } else if who == format!("Account {}", short(account)) {
        lang.message(who).into_owned()
    } else {
        who.to_owned()
    }
}

fn status_text(status: InvitationStatus) -> &'static str {
    match status {
        InvitationStatus::Pending => "waiting for them to accept",
        InvitationStatus::Accepted => "accepted, waiting for approval",
    }
}

/// The text of a member's or an invitation's role, in lower case.
fn role_word(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Admin => "admin",
        Role::Editor => "editor",
        Role::Viewer => "viewer",
    }
}

impl MembersScreen {
    /// The section for `account` in the workspace whose verified policy
    /// head is `snapshot`, with the server's open `invitations`. The
    /// rights follow §8: an owner gives any role but owner and removes
    /// anyone else, an admin moves editors and viewers between those two
    /// roles and removes them, and only the owner invites admins and
    /// transfers ownership.
    pub fn of(snapshot: &Snapshot, account: Id, invitations: &[WorkspaceInvitation]) -> Self {
        let you = snapshot.role(&account);
        let devices = |member: &Id| {
            snapshot
                .devices
                .values()
                .filter(|d| d.account == *member && !d.recovery)
                .count()
        };
        let mut members: Vec<MemberEntry> = snapshot
            .members
            .iter()
            .map(|(id, member)| {
                let mine = *id == account;
                let roles = match (you, member.role) {
                    (_, Role::Owner) => Vec::new(),
                    _ if mine => Vec::new(),
                    (Some(Role::Owner), current) => [Role::Admin, Role::Editor, Role::Viewer]
                        .into_iter()
                        .filter(|r| *r != current)
                        .collect(),
                    (Some(Role::Admin), Role::Editor) => vec![Role::Viewer],
                    (Some(Role::Admin), Role::Viewer) => vec![Role::Editor],
                    _ => Vec::new(),
                };
                let removable = !mine
                    && match (you, member.role) {
                        (_, Role::Owner) => false,
                        (Some(Role::Owner), _) => true,
                        (Some(Role::Admin), Role::Editor | Role::Viewer) => true,
                        _ => false,
                    };
                let count = devices(id);
                let who = if mine {
                    "You".to_owned()
                } else {
                    format!("Account {}", short(id))
                };
                let devices = match count {
                    1 => "1 device".to_owned(),
                    n => format!("{n} devices"),
                };
                MemberEntry {
                    account: *id,
                    label: format!("{who}, {}, {devices}", role_word(member.role)),
                    role: member.role,
                    you: mine,
                    roles,
                    removable,
                    transferable: you == Some(Role::Owner) && !mine,
                }
            })
            .collect();
        members.sort_by_key(|m| (!m.you, m.role, m.account));
        let manages = matches!(you, Some(Role::Owner | Role::Admin));
        let invitations = if manages {
            invitations
                .iter()
                .map(|i| InvitationEntry {
                    invitation: i.invitation,
                    label: format!(
                        "{} invitation, {}, expires {}",
                        role_name(i.role),
                        status_text(i.status),
                        local_time(i.expires_at)
                    ),
                    role: i.role,
                    status: i.status,
                    sent_here: i.sent_here,
                    returning: i
                        .accepted_by
                        .filter(|a| snapshot.former.contains_key(a))
                        .map(|_| {
                            "A former member. Once approved, it can read what members wrote while it was away.".to_owned()
                        }),
                })
                .collect()
        } else {
            Vec::new()
        };
        let invite_roles = match you {
            Some(Role::Owner) => vec![Role::Admin, Role::Editor, Role::Viewer],
            Some(Role::Admin) => vec![Role::Editor, Role::Viewer],
            _ => Vec::new(),
        };
        Self {
            unavailable: None,
            you,
            members,
            invitations,
            invite_roles,
            may_leave: you.is_some_and(|r| r != Role::Owner),
            may_restrict: manages,
            ..Self::default()
        }
    }

    /// Adds the invited devices that wait for this computer: `requests`
    /// holds only those whose proof checked out (§11).
    pub fn with_requests(mut self, snapshot: &Snapshot, requests: &[InvitedRequest]) -> Self {
        self.requests = requests
            .iter()
            .map(|request| MemberRequest {
                commit: request.commit,
                label: format!("{} invitation, accepted", role_name(request.role)),
                fingerprint: fingerprint(&request.fingerprint),
                returning: snapshot.former.contains_key(&request.card.account).then(|| {
                    "A former member. Once approved, it can read what members wrote while it was away.".to_owned()
                }),
            })
            .collect();
        self
    }

    /// Puts the name each member gave before the account it belongs to. The
    /// account stays, as anyone may take any name.
    pub fn with_names(mut self, sync: &WorkspaceSync) -> Self {
        let grants = self.folders.iter_mut().flat_map(|folder| {
            folder
                .grants
                .iter_mut()
                .map(|grant| (grant.account, &mut grant.label))
        });
        let members = self
            .members
            .iter_mut()
            .map(|member| (member.account, &mut member.label));
        for (account, label) in members.chain(grants) {
            let known = format!("Account {}", short(&account));
            if let Some(rest) = label.strip_prefix(&known)
                && let Some(name) = sync.name_of(&account)
            {
                // A comma ends who the label is about.
                let name = name.replace(',', " ");
                *label = format!("{name} ({}){rest}", short(&account));
            }
        }
        self
    }

    /// Adds the restricted folders, and what waits for you on this device.
    pub fn with_folders(mut self, policy: &PolicyChain, account: Id, sync: &WorkspaceSync) -> Self {
        let snapshot = policy.head_snapshot();
        let admin = matches!(snapshot.role(&account), Some(Role::Owner | Role::Admin));
        let name = |id: &Id| {
            if *id == account {
                "You".to_owned()
            } else {
                format!("Account {}", short(id))
            }
        };
        for (domain, entry) in snapshot.domains.iter().filter(|(_, d)| d.restricted) {
            let manages = snapshot.manages(&account, domain);
            if !manages && !admin && !entry.access.contains_key(&account) {
                continue;
            }
            let label = sync
                .domain_roots()
                .iter()
                .find(|root| root.domain == *domain)
                .map_or_else(
                    || format!("Restricted folder {}", short(domain)),
                    |root| root.folder.clone(),
                );
            let grants = entry
                .access
                .iter()
                .map(|(id, level)| FolderGrant {
                    account: *id,
                    label: format!("{}, {}", name(id), level_word(*level)),
                    removable: *id != account && (manages || admin),
                    may_hand_off: *id != account && manages,
                })
                .collect();
            let had_access = |id: &Id| {
                (1..snapshot.revision).any(|revision| {
                    policy
                        .at(revision)
                        .and_then(|s| s.domains.get(domain))
                        .is_some_and(|d| d.access.contains_key(id))
                })
            };
            let candidates = if manages {
                snapshot
                    .members
                    .keys()
                    .filter(|id| !entry.access.contains_key(id))
                    .map(|id| FolderCandidate {
                        account: *id,
                        label: name(id),
                        returning: had_access(id).then(|| {
                            "Had access before. Granted again, it can read what was written while it was away.".to_owned()
                        }),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            self.folders.push(FolderEntry {
                domain: *domain,
                label,
                grants,
                candidates,
                deletable: manages || admin,
            });
        }
        let people = |n: usize| match n {
            1 => "1 more person".to_owned(),
            n => format!("{n} more people"),
        };
        self.moves = sync
            .moves_for_review()
            .iter()
            .map(|review| MoveEntry {
                rid: review.rid,
                path: review.path.clone(),
                people: review.people,
                shown: review.shown.clone(),
            })
            .collect();
        let held = sync.held_files();
        let mut folders: Vec<&str> = held.iter().map(|f| f.folder.as_str()).collect();
        folders.dedup();
        self.held = folders
            .into_iter()
            .map(|folder| {
                let files: Vec<_> = held.iter().filter(|f| f.folder == folder).collect();
                let readers = files.iter().flat_map(|f| &f.readers).copied();
                let reach: BTreeSet<Id> = readers.collect();
                HeldEntry {
                    folder: folder.to_owned(),
                    label: held_label(files.len(), folder, &people(reach.len())),
                    people: reach,
                }
            })
            .collect();
        self.moved_in = match sync.moved_in() {
            [] => None,
            [(_, path)] => Some(format!(
                "You moved {path} into a restricted folder. Anyone who reads its old folder keeps its earlier versions."
            )),
            many => Some(format!(
                "You moved {} files into a restricted folder. Anyone who reads their old folder keeps their earlier versions.",
                many.len()
            )),
        };
        self
    }
}

/// What a held folder's row says before translation: one file or several,
/// and the people who would newly read them.
fn held_label(files: usize, folder: &str, people: &str) -> String {
    match files {
        1 => format!("1 file in {folder} waits for you. Confirming shows it to {people}."),
        count => {
            format!("{count} files in {folder} wait for you. Confirming shows them to {people}.")
        }
    }
}

fn level_word(level: Level) -> &'static str {
    match level {
        Level::Read => "can read",
        Level::Write => "can edit",
        Level::Manage => "manages",
    }
}

/// What you do in the Members section.
#[derive(Clone, PartialEq, Eq)]
pub enum MembersAction {
    /// The section opened: list the members and invitations again.
    Refresh,
    /// Create an invitation with this role and copy its link.
    Invite {
        /// The role it grants.
        role: Role,
        /// Your name, as the invitee sees it.
        your_name: String,
    },
    /// Give the name the other members see.
    SetName(String),
    /// Copy again the link of an invitation this computer sent.
    CopyLink(Id),
    /// The window copied the link.
    Copied,
    /// Revoke an invitation, so its link stops working.
    Revoke(Id),
    /// Give a member another role.
    SetRole {
        /// The member's account.
        account: Id,
        /// The new role.
        role: Role,
    },
    /// Remove a member with every one of its devices.
    Remove(Id),
    /// Make another member the owner; you become an admin.
    TransferOwner(Id),
    /// Leave the workspace.
    Leave,
    /// Offer to approve the invited device with this commitment.
    Approve(Digest),
    /// The approval codes match: add the member.
    ConfirmApproval,
    /// End the approval in progress.
    CancelApproval,
    /// Restrict a folder to you, for now.
    Restrict(String),
    /// Give an account access to a restricted folder.
    Grant {
        /// The folder's domain.
        domain: Id,
        /// The account.
        account: Id,
        /// What it may do.
        level: Level,
    },
    /// Take an account off a restricted folder.
    TakeOff {
        /// The folder's domain.
        domain: Id,
        /// The account.
        account: Id,
    },
    /// Hand a restricted folder to an account and take yourself off.
    HandOff {
        /// The folder's domain.
        domain: Id,
        /// The account.
        account: Id,
    },
    /// Delete a restricted folder's restriction.
    DeleteFolder(Id),
    /// Confirm a move that would show a file to more people.
    ConfirmMove {
        /// The object.
        rid: Id,
        /// What the row said.
        shown: Shown,
    },
    /// Confirm where a held folder's files go.
    ConfirmHeld {
        /// The folder.
        folder: String,
        /// The accounts the row counted.
        people: BTreeSet<Id>,
    },
    /// Dismiss the warning about files moved into a restricted folder.
    DismissMovedIn,
}

impl std::fmt::Debug for MembersAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MembersAction::Refresh => f.write_str("Refresh"),
            MembersAction::Invite { role, .. } => f
                .debug_struct("Invite")
                .field("role", role)
                .finish_non_exhaustive(),
            MembersAction::SetName(_) => f.write_str("SetName"),
            MembersAction::CopyLink(id) => f.debug_tuple("CopyLink").field(id).finish(),
            MembersAction::Copied => f.write_str("Copied"),
            MembersAction::Revoke(id) => f.debug_tuple("Revoke").field(id).finish(),
            MembersAction::SetRole { account, role } => f
                .debug_struct("SetRole")
                .field("account", account)
                .field("role", role)
                .finish(),
            MembersAction::Remove(id) => f.debug_tuple("Remove").field(id).finish(),
            MembersAction::TransferOwner(id) => f.debug_tuple("TransferOwner").field(id).finish(),
            MembersAction::Leave => f.write_str("Leave"),
            MembersAction::Approve(commit) => f.debug_tuple("Approve").field(commit).finish(),
            MembersAction::ConfirmApproval => f.write_str("ConfirmApproval"),
            MembersAction::CancelApproval => f.write_str("CancelApproval"),
            MembersAction::Restrict(_) => f.write_str("Restrict"),
            MembersAction::Grant { domain, level, .. } => f
                .debug_struct("Grant")
                .field("domain", domain)
                .field("level", level)
                .finish_non_exhaustive(),
            MembersAction::TakeOff { domain, .. } => f
                .debug_struct("TakeOff")
                .field("domain", domain)
                .finish_non_exhaustive(),
            MembersAction::HandOff { domain, .. } => f
                .debug_struct("HandOff")
                .field("domain", domain)
                .finish_non_exhaustive(),
            MembersAction::DeleteFolder(id) => f.debug_tuple("DeleteFolder").field(id).finish(),
            MembersAction::ConfirmMove { rid, .. } => {
                f.debug_tuple("ConfirmMove").field(rid).finish()
            }
            MembersAction::ConfirmHeld { .. } => f.write_str("ConfirmHeld"),
            MembersAction::DismissMovedIn => f.write_str("DismissMovedIn"),
        }
    }
}

/// Carries out what you do in the Members section and reports what it
/// shows.
pub trait MembersBackend: Send + Sync {
    /// What the section shows now.
    fn screen(&self) -> MembersScreen;
    /// Starts `action`; the section changes once it runs.
    fn act(&self, action: MembersAction);
    /// Calls `wake` whenever the section changes.
    fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>);
}

/// The backend of an app without a sync account.
pub struct NoMembers {
    screen: Mutex<MembersScreen>,
}

impl Default for NoMembers {
    fn default() -> Self {
        Self {
            screen: Mutex::new(MembersScreen {
                unavailable: Some(NEEDS_ACCOUNT.into()),
                ..MembersScreen::default()
            }),
        }
    }
}

impl MembersBackend for NoMembers {
    fn screen(&self) -> MembersScreen {
        self.screen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn act(&self, _action: MembersAction) {}

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn a_single_held_file_waits_in_the_singular() {
        let one = held_label(1, "Pay", "1 more person");
        assert_eq!(
            one,
            "1 file in Pay waits for you. Confirming shows it to 1 more person."
        );
        let two = held_label(2, "Pay", "2 more people");
        assert_eq!(
            two,
            "2 files in Pay wait for you. Confirming shows them to 2 more people."
        );
        assert_eq!(
            Lang::Fr.message(&one),
            "1 fichier dans Pay vous attend. Confirmer le montre à 1 personne de plus."
        );
        assert_eq!(
            Lang::Es.message(&one),
            "1 archivo en Pay te espera. Al confirmar, se muestra a 1 persona más."
        );
        assert_eq!(
            Lang::Fr.message(&two),
            "2 fichiers dans Pay vous attendent. Confirmer les montre à 2 personnes de plus."
        );
        assert_eq!(
            Lang::Es.message(&two),
            "2 archivos en Pay te esperan. Al confirmar, se muestran a 2 personas más."
        );
    }

    #[test]
    fn user_named_folders_and_members_are_never_translated() {
        let domain = Id([0xab; 16]);
        let account = Id([0x12; 16]);

        // Restricted folder with a user-supplied name matching a UI label stays verbatim.
        for folder_name in ["General", "Editor", "Undo", "Sign in", "Calendar", "You"] {
            let entry = FolderEntry {
                domain,
                label: folder_name.to_owned(),
                grants: Vec::new(),
                candidates: Vec::new(),
                deletable: true,
            };
            assert_eq!(entry.label_in(Lang::Fr), folder_name);
            assert_eq!(entry.label_in(Lang::Es), folder_name);
        }

        // Unknown-path fallback DOES localize.
        let fallback = FolderEntry {
            domain,
            label: format!("Restricted folder {}", short(&domain)),
            grants: Vec::new(),
            candidates: Vec::new(),
            deletable: true,
        };
        assert_eq!(
            fallback.label_in(Lang::Fr),
            format!("Dossier restreint {}", short(&domain))
        );
        assert_eq!(
            fallback.label_in(Lang::Es),
            format!("Carpeta restringida {}", short(&domain))
        );

        // User-named members keep their name verbatim while role and device count translate.
        let named_member = MemberEntry {
            account,
            label: format!("Editor ({}), owner, 2 devices", short(&account)),
            role: Role::Owner,
            you: false,
            roles: Vec::new(),
            removable: false,
            transferable: false,
        };
        assert_eq!(
            named_member.label_in(Lang::Fr),
            format!("Editor ({}), propriétaire, 2 appareils", short(&account))
        );
        assert_eq!(
            named_member.label_in(Lang::Es),
            format!("Editor ({}), propietario, 2 dispositivos", short(&account))
        );

        let named_you = MemberEntry {
            account,
            label: "You, owner, 1 device".to_owned(),
            role: Role::Owner,
            you: true,
            roles: Vec::new(),
            removable: false,
            transferable: false,
        };
        assert_eq!(
            named_you.label_in(Lang::Fr),
            "Vous, propriétaire, 1 appareil"
        );
        assert_eq!(
            named_you.label_in(Lang::Es),
            "Tú, propietario, 1 dispositivo"
        );

        // A user-named FolderGrant or FolderCandidate matching a UI string stays verbatim.
        let grant = FolderGrant {
            account,
            label: "Editor, can read".to_owned(),
            removable: true,
            may_hand_off: false,
        };
        assert_eq!(grant.label_in(Lang::Fr), "Editor, lecture");
        assert_eq!(grant.label_in(Lang::Es), "Editor, puede leer");

        let candidate = FolderCandidate {
            account,
            label: "General".to_owned(),
            returning: None,
        };
        assert_eq!(candidate.label_in(Lang::Fr), "General");
        assert_eq!(candidate.label_in(Lang::Es), "General");
    }
}
