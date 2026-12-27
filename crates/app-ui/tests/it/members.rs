//! Settings' Members section through AccessKit (sync-v2.md §8, §11): a
//! workspace that doesn't sync shows no People section; otherwise the section
//! lists the members with the role changes and removal your role allows,
//! and the open invitations with their role and status, Copy link and
//! Revoke. A row leaves once the invitation ends, and removing a member
//! asks first and says that copies they have stay with them.

use crate::support;
use std::sync::{Arc, Mutex};

use app_core::members::{
    Digest, FolderCandidate, FolderEntry, FolderGrant, HeldEntry, Id, InvitationEntry,
    InvitationStatus, Level, LinkText, MemberApproval, MemberEntry, MemberRequest, MembersAction,
    MembersBackend, MembersScreen, MoveEntry, NEEDS_ACCOUNT, NEEDS_SYNC, Role, UNREACHABLE,
};
use app_core::{App, settings_section};
use app_ui::NouraUi;
use egui::accesskit;
use egui_kittest::{Harness, kittest::Queryable};
use support::FakePicker;

#[derive(Default)]
struct FakeMembers {
    screen: Mutex<MembersScreen>,
    actions: Mutex<Vec<MembersAction>>,
}

impl FakeMembers {
    fn show(&self, screen: MembersScreen) {
        *self.screen.lock().unwrap() = screen;
    }

    fn taken(&self) -> Vec<MembersAction> {
        std::mem::take(&mut *self.actions.lock().unwrap())
    }
}

impl MembersBackend for FakeMembers {
    fn screen(&self) -> MembersScreen {
        self.screen.lock().unwrap().clone()
    }

    fn act(&self, action: MembersAction) {
        if action == MembersAction::Copied {
            self.screen.lock().unwrap().copy = None;
        }
        self.actions.lock().unwrap().push(action);
    }

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

fn harness(app_data: &std::path::Path, members: Arc<FakeMembers>) -> Harness<'static, NouraUi> {
    let app = App::launch(app_data);
    app.set_members_backend(members);
    let section = Some(settings_section::SYNC);
    support::settings_window(app, section, FakePicker::default())
}

const BEN: Id = Id([2; 16]);
const CLEO: Id = Id([3; 16]);
const PENDING: Id = Id([4; 16]);
const ACCEPTED: Id = Id([5; 16]);

fn member(account: Id, label: &str, role: Role, roles: Vec<Role>, removable: bool) -> MemberEntry {
    MemberEntry {
        account,
        label: label.into(),
        role,
        you: false,
        roles,
        removable,
        transferable: false,
    }
}

fn invitation(id: Id, label: &str, role: Role, status: InvitationStatus) -> InvitationEntry {
    InvitationEntry {
        invitation: id,
        label: label.into(),
        role,
        status,
        sent_here: true,
        returning: None,
    }
}

/// An admin's view: Ana owns the workspace, Ben edits, Cleo views, and
/// two invitations are open.
fn admin_screen() -> MembersScreen {
    MembersScreen {
        you: Some(Role::Admin),
        your_name: Some(String::new()),
        members: vec![
            MemberEntry {
                you: true,
                ..member(Id([1; 16]), "You, admin, 1 device", Role::Admin, vec![], false)
            },
            member(Id([9; 16]), "Account 09090909, owner, 2 devices", Role::Owner, vec![], false),
            member(BEN, "Account 02020202, editor, 1 device", Role::Editor, vec![Role::Viewer], true),
            member(CLEO, "Account 03030303, viewer, 1 device", Role::Viewer, vec![Role::Editor], true),
        ],
        invitations: vec![
            invitation(
                PENDING,
                "Editor invitation, waiting for them to accept, expires 2026-11-06 10:00",
                Role::Editor,
                InvitationStatus::Pending,
            ),
            InvitationEntry {
                sent_here: false,
                returning: Some(
                    "A former member. Once approved, it can read what members wrote while it was away.".into(),
                ),
                ..invitation(
                    ACCEPTED,
                    "Viewer invitation, accepted, waiting for approval, expires 2026-11-07 09:30",
                    Role::Viewer,
                    InvitationStatus::Accepted,
                )
            },
        ],
        invite_roles: vec![Role::Editor, Role::Viewer],
        may_leave: true,
        ..MembersScreen::default()
    }
}

#[test]
fn people_waits_until_the_workspace_syncs() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    for why in [NEEDS_ACCOUNT, NEEDS_SYNC, UNREACHABLE] {
        members.show(MembersScreen {
            unavailable: Some(why.into()),
            ..MembersScreen::default()
        });
        let harness = harness(app_data.path(), members.clone());
        assert!(
            harness
                .query_by_role_and_label(accesskit::Role::Group, "People")
                .is_none()
        );
        assert!(harness.query_by_label(why).is_none());
        assert_eq!(members.taken(), vec![MembersAction::Refresh]);
    }
    members.show(admin_screen());
    let harness = harness(app_data.path(), members.clone());
    harness.get_by_role_and_label(accesskit::Role::Group, "People");
}

#[test]
fn invitations_show_their_role_and_status_and_leave_once_they_end() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(admin_screen());
    let mut harness = harness(app_data.path(), members.clone());
    assert_eq!(members.taken(), vec![MembersAction::Refresh]);

    let pending = harness.get_by_role_and_label(
        accesskit::Role::Group,
        "Editor invitation, waiting for them to accept, expires 2026-11-06 10:00",
    );
    pending
        .get_by_role_and_label(accesskit::Role::Button, "Copy link")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::CopyLink(PENDING)]);

    let accepted = harness.get_by_role_and_label(
        accesskit::Role::Group,
        "Viewer invitation, accepted, waiting for approval, expires 2026-11-07 09:30",
    );
    assert!(
        accepted
            .query_by_role_and_label(accesskit::Role::Button, "Copy link")
            .is_none(),
        "only the computer that sent it copies its link"
    );
    accepted.get_by_label("Only the computer that sent it can approve.");
    accepted.get_by_role_and_label(
        accesskit::Role::Alert,
        "A former member. Once approved, it can read what members wrote while it was away.",
    );
    accepted
        .get_by_role_and_label(accesskit::Role::Button, "Revoke")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::Revoke(ACCEPTED)]);

    // The server stopped listing both: one was revoked, the other
    // approved or expired.
    members.show(MembersScreen {
        invitations: Vec::new(),
        notice: Some("Invitation revoked".into()),
        ..admin_screen()
    });
    harness.run();
    harness.get_by_label("Invitation revoked");
    harness.get_by_label("No open invitations.");
    assert!(
        harness
            .query_by_role_and_label(
                accesskit::Role::Group,
                "Editor invitation, waiting for them to accept, expires 2026-11-06 10:00",
            )
            .is_none()
    );
}

#[test]
fn an_admin_invites_editors_and_viewers_with_a_name() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(admin_screen());
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();
    assert!(
        harness
            .query_by_role_and_label(accesskit::Role::Button, "Invite admin")
            .is_none(),
        "only the owner invites admins"
    );
    harness
        .get_by_role_and_label(accesskit::Role::TextInput, "Your name")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::TextInput, "Your name")
        .type_text("Cleo");
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Button, "Invite editor")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![
            MembersAction::SetName("Cleo".into()),
            MembersAction::Invite {
                role: Role::Editor,
                your_name: "Cleo".into(),
            },
        ]
    );

    // The new link goes to the clipboard once.
    members.show(MembersScreen {
        copy: Some(LinkText(
            "https://sync.example.com/invite/abc#def".to_owned().into(),
        )),
        ..admin_screen()
    });
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::Copied]);
}

#[test]
fn roles_change_and_a_removal_asks_first() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(admin_screen());
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();

    let owner =
        harness.get_by_role_and_label(accesskit::Role::Group, "Account 09090909, owner, 2 devices");
    assert!(
        owner
            .query_by_role_and_label(accesskit::Role::Button, "Remove")
            .is_none(),
        "an admin doesn't remove the owner"
    );
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Account 02020202, editor, 1 device")
        .get_by_role_and_label(accesskit::Role::Button, "Make viewer")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![MembersAction::SetRole {
            account: BEN,
            role: Role::Viewer,
        }]
    );

    harness
        .get_by_role_and_label(accesskit::Role::Group, "Account 03030303, viewer, 1 device")
        .get_by_role_and_label(accesskit::Role::Button, "Remove")
        .click();
    harness.run();
    assert!(
        members.taken().is_empty(),
        "nothing goes out before you confirm"
    );
    let confirm = harness.get_by_role_and_label(accesskit::Role::Group, "Confirm");
    confirm.get_by_label(
        "Remove Account 03030303? They stop syncing and Noura changes the key. They keep files they already have.",
    );
    confirm
        .get_by_role_and_label(accesskit::Role::Button, "Remove")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::Remove(CLEO)]);

    members.show(MembersScreen {
        members: admin_screen().members[..3].to_vec(),
        notice: Some("Member removed. They keep files they already have.".into()),
        ..admin_screen()
    });
    harness.run();
    harness.get_by_label("Member removed. They keep files they already have.");
    assert!(
        harness
            .query_by_role_and_label(accesskit::Role::Group, "Account 03030303, viewer, 1 device")
            .is_none()
    );

    // Leaving asks too.
    harness
        .get_by_role_and_label(accesskit::Role::Button, "Leave workspace")
        .scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Button, "Leave workspace")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Confirm")
        .get_by_role_and_label(accesskit::Role::Button, "Leave")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::Leave]);
}

#[test]
fn the_owner_transfers_ownership_before_leaving() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(MembersScreen {
        you: Some(Role::Owner),
        members: vec![
            MemberEntry {
                you: true,
                ..member(
                    Id([1; 16]),
                    "You, owner, 1 device",
                    Role::Owner,
                    vec![],
                    false,
                )
            },
            MemberEntry {
                transferable: true,
                ..member(
                    BEN,
                    "Account 02020202, editor, 1 device",
                    Role::Editor,
                    vec![Role::Admin, Role::Viewer],
                    true,
                )
            },
        ],
        invite_roles: vec![Role::Admin, Role::Editor, Role::Viewer],
        may_leave: false,
        ..MembersScreen::default()
    });
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();
    harness.get_by_label("Make another member the owner first.");
    harness.get_by_role_and_label(accesskit::Role::Button, "Invite admin");
    let ben =
        harness.get_by_role_and_label(accesskit::Role::Group, "Account 02020202, editor, 1 device");
    ben.get_by_role_and_label(accesskit::Role::Button, "Make admin");
    ben.get_by_role_and_label(accesskit::Role::Button, "Make owner")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Confirm")
        .get_by_role_and_label(accesskit::Role::Button, "Make owner")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::TransferOwner(BEN)]);
}

const PAY: Id = Id([6; 16]);

fn folders_screen() -> MembersScreen {
    MembersScreen {
        you: Some(Role::Owner),
        may_restrict: true,
        folders: vec![FolderEntry {
            domain: PAY,
            label: "Pay".into(),
            grants: vec![FolderGrant {
                account: BEN,
                label: "Account 02020202, can read".into(),
                removable: true,
                may_hand_off: true,
            }],
            candidates: vec![FolderCandidate {
                account: CLEO,
                label: "Account 03030303".into(),
                returning: Some("Had access before. Granted again, it can read what was written while it was away.".into()),
            }],
            deletable: true,
        }],
        moves: vec![MoveEntry {
            rid: PENDING,
            path: "Salaries.md".into(),
            people: 1,
            shown: Default::default(),
        }],
        held: vec![HeldEntry {
            folder: "Old".into(),
            label: "2 files in Old wait for you. Confirming shows them to 3 more people.".into(),
            people: [CLEO].into(),
        }],
        moved_in: Some("You moved Plan.md into a restricted folder. Its earlier versions stay in the log of the folder it left, and anyone who reads that log keeps them.".into()),
        ..MembersScreen::default()
    }
}

/// The Members section with a row of every kind in it.
pub(crate) fn with_every_row(app_data: &std::path::Path) -> Harness<'static, NouraUi> {
    let members = Arc::new(FakeMembers::default());
    let admin = admin_screen();
    members.show(MembersScreen {
        members: admin.members,
        invitations: admin.invitations,
        ..folders_screen()
    });
    harness(app_data, members)
}

#[test]
fn moves_and_held_folders_wait_with_their_counts_and_the_warning_shows() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(folders_screen());
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();

    harness.get_by_role_and_label(
        accesskit::Role::Alert,
        "You moved Plan.md into a restricted folder. Its earlier versions stay in the log of the folder it left, and anyone who reads that log keeps them.",
    );
    harness
        .get_by_role_and_label(
            accesskit::Role::Group,
            "Salaries.md seems to come from a restricted folder. Moving it shows it to 1 more person.",
        )
        .get_by_role_and_label(accesskit::Role::Button, "Move")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![MembersAction::ConfirmMove {
            rid: PENDING,
            shown: Default::default(),
        }]
    );

    harness
        .get_by_role_and_label(
            accesskit::Role::Group,
            "2 files in Old wait for you. Confirming shows them to 3 more people.",
        )
        .get_by_role_and_label(accesskit::Role::Button, "Confirm")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![MembersAction::ConfirmHeld {
            folder: "Old".into(),
            people: [CLEO].into(),
        }]
    );
}

#[test]
fn taking_a_member_off_a_folder_says_their_copies_stay_and_a_returning_grant_warns() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(folders_screen());
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();

    harness.get_by_role_and_label(
        accesskit::Role::Alert,
        "Had access before. Granted again, it can read what was written while it was away.",
    );
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Pay")
        .get_by_role_and_label(accesskit::Role::Button, "Remove access")
        .click();
    harness.run();
    assert!(members.taken().is_empty(), "it asks first");
    harness.get_by_label_contains("They keep copies they have.");
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Confirm")
        .get_by_role_and_label(accesskit::Role::Button, "Remove access")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![MembersAction::TakeOff {
            domain: PAY,
            account: BEN
        }]
    );
}

#[test]
fn a_grant_reaches_the_backend() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(folders_screen());
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Pay")
        .get_by_role_and_label(accesskit::Role::Button, "Can edit")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![MembersAction::Grant {
            domain: PAY,
            account: CLEO,
            level: Level::Write
        }]
    );
}

/// The files that wait for you read in your language.
#[test]
fn files_that_wait_read_in_french_and_spanish() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(folders_screen());
    let mut harness = harness(app_data.path(), members);
    for (language, line) in [
        (
            app_core::LanguageChoice::Fr,
            "2 fichiers dans Old : confirmation attendue. Confirmer les montre à 3 personnes de plus.",
        ),
        (
            app_core::LanguageChoice::Es,
            "2 archivos en Old: falta tu confirmación. Al confirmar, se muestran a 3 personas más.",
        ),
    ] {
        harness.state_mut().app_mut().set_language(language);
        harness.run();
        harness.get_by_role_and_label(accesskit::Role::Group, line);
    }
}

const RETURNING: &str =
    "A former member. Once approved, it can read what members wrote while it was away.";
const FINGERPRINT: &str = "0a1b 2c3d 4e5f 6071";

/// The inviting computer lists the invited device, warns about a member
/// coming back, and adds it only after the codes match.
#[test]
fn the_inviting_computer_approves_a_new_member_after_the_code() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(MembersScreen {
        requests: vec![MemberRequest {
            commit: Digest::ZERO,
            label: "Editor invitation, accepted".into(),
            fingerprint: FINGERPRINT.into(),
            returning: Some(RETURNING.into()),
        }],
        ..admin_screen()
    });
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();

    let row = harness.get_by_role_and_label(accesskit::Role::Group, "Editor invitation, accepted");
    assert!(
        row.query_by_label(FINGERPRINT).is_none(),
        "the device fingerprint stays out of the normal row"
    );
    row.get_by_role_and_label(accesskit::Role::Alert, RETURNING);
    row.get_by_role_and_label(accesskit::Role::Button, "Approve")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::Approve(Digest::ZERO)]);

    members.show(MembersScreen {
        approval: Some(MemberApproval {
            fingerprint: FINGERPRINT.into(),
            code: None,
            returning: Some(RETURNING.into()),
        }),
        ..admin_screen()
    });
    harness.run();
    harness.get_by_label("Waiting for their code\u{2026}");
    assert!(
        harness
            .query_by_role_and_label(accesskit::Role::Button, "Codes match")
            .is_none(),
        "nothing to confirm before the code"
    );

    members.show(MembersScreen {
        approval: Some(MemberApproval {
            fingerprint: FINGERPRINT.into(),
            code: Some("1234 5678".into()),
            returning: Some(RETURNING.into()),
        }),
        ..admin_screen()
    });
    harness.run();
    let approval = harness.get_by_role_and_label(accesskit::Role::Group, "Approving a new member");
    approval.get_by_label("1234 5678");
    assert!(
        approval.query_by_label(FINGERPRINT).is_none(),
        "the code is enough to compare"
    );
    approval.get_by_role_and_label(accesskit::Role::Alert, RETURNING);
    approval
        .get_by_role_and_label(accesskit::Role::Button, "Codes match")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::ConfirmApproval]);
    harness
        .get_by_role_and_label(accesskit::Role::Button, "Cancel")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::CancelApproval]);
}
