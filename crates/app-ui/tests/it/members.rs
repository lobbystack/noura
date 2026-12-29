//! Settings' Members section through AccessKit (sync-v2.md §8, §11): a
//! workspace that doesn't sync shows no People cards; otherwise Sync renders
//! separate cards for People, Invitations, Restricted folders, and Leave
//! workspace, with role dropdowns, an invite role picker, and confirmation
//! dialogs before destructive actions.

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
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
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
                ..member(
                    Id([1; 16]),
                    "You, admin, 1 device",
                    Role::Admin,
                    vec![],
                    false,
                )
            },
            member(
                Id([9; 16]),
                "Account 09090909, owner, 2 devices",
                Role::Owner,
                vec![],
                false,
            ),
            member(
                BEN,
                "Account 02020202, editor, 1 device",
                Role::Editor,
                vec![Role::Viewer],
                true,
            ),
            member(
                CLEO,
                "Account 03030303, viewer, 1 device",
                Role::Viewer,
                vec![Role::Editor],
                true,
            ),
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
        assert!(
            harness
                .query_by_role_and_label(accesskit::Role::Group, "Invitations")
                .is_none()
        );
        assert!(harness.query_by_label(why).is_none());
        assert_eq!(members.taken(), vec![MembersAction::Refresh]);
    }
    members.show(admin_screen());
    let harness = harness(app_data.path(), members.clone());
    harness.get_by_role_and_label(accesskit::Role::Group, "People");
    harness.get_by_role_and_label(accesskit::Role::Group, "Invitations");
    assert!(
        harness.query_by_label_contains("Your role").is_none(),
        "your role appears in your own row instead of a redundant summary line"
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn invitations_show_their_role_and_status_and_leave_once_they_end() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(admin_screen());
    let mut harness = harness(app_data.path(), members.clone());
    assert_eq!(members.taken(), vec![MembersAction::Refresh]);

    let invitations = harness.get_by_role_and_label(accesskit::Role::Group, "Invitations");
    let pending = invitations.get_by_role_and_label(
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
        .scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(
            accesskit::Role::Group,
            "Viewer invitation, accepted, waiting for approval, expires 2026-11-07 09:30",
        )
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
    assert!(
        harness.query_by_label("No open invitations.").is_none(),
        "empty invitations stay clean without filler text"
    );
    assert!(
        harness
            .query_by_role_and_label(
                accesskit::Role::Group,
                "Editor invitation, waiting for them to accept, expires 2026-11-06 10:00",
            )
            .is_none()
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn an_admin_invites_editors_and_viewers_with_a_name() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(admin_screen());
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();

    // The invite role picker defaults to Editor and omits Admin for an admin.
    let picker = harness.get_by_role_and_label(accesskit::Role::ComboBox, "Invite role");
    assert_eq!(picker.accesskit_node().value().as_deref(), Some("Editor"));
    picker.click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(accesskit::Role::MenuItem, "Admin")
            .is_none(),
        "only the owner invites admins"
    );
    harness
        .get_by_role_and_label(accesskit::Role::MenuItem, "Editor")
        .click();
    harness.run();

    harness
        .get_by_role_and_label(accesskit::Role::TextInput, "Your name")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::TextInput, "Your name")
        .type_text("Cleo");
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Button, "Invite")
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

    // Switch invite role to Viewer and invite again.
    harness
        .get_by_role_and_label(accesskit::Role::ComboBox, "Invite role")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::MenuItem, "Viewer")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Button, "Invite")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![MembersAction::Invite {
            role: Role::Viewer,
            your_name: "Cleo".into(),
        }]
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
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn roles_change_and_a_removal_asks_first() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(admin_screen());
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();

    // Non-actionable rows (yourself and Owner) show a role badge, no dropdown.
    let you = harness.get_by_role_and_label(accesskit::Role::Group, "You, admin, 1 device");
    you.get_by_label("Admin");
    assert!(
        you.query_by_role_and_label(accesskit::Role::ComboBox, "Role")
            .is_none()
    );

    let owner =
        harness.get_by_role_and_label(accesskit::Role::Group, "Account 09090909, owner, 2 devices");
    owner.get_by_label("Owner");
    assert!(
        owner
            .query_by_role_and_label(accesskit::Role::ComboBox, "Role")
            .is_none(),
        "an admin can't change or remove the owner"
    );

    // Change Ben from Editor to Viewer via the role dropdown.
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Account 02020202, editor, 1 device")
        .get_by_role_and_label(accesskit::Role::ComboBox, "Role")
        .click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(accesskit::Role::MenuItem, "Admin")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(accesskit::Role::MenuItem, "Make owner")
            .is_none()
    );
    harness
        .get_by_role_and_label(accesskit::Role::MenuItem, "Viewer")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![MembersAction::SetRole {
            account: BEN,
            role: Role::Viewer,
        }]
    );

    // Remove Cleo via the role dropdown; it asks before removing.
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Account 03030303, viewer, 1 device")
        .get_by_role_and_label(accesskit::Role::ComboBox, "Role")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::MenuItem, "Remove")
        .click();
    harness.run();
    assert!(
        members.taken().is_empty(),
        "nothing goes out before you confirm"
    );
    let confirm = harness.get_by_role_and_label(accesskit::Role::Group, "Confirm");
    confirm.get_by_label("Account 03030303 stops syncing.");
    confirm
        .get_by_role_and_label(accesskit::Role::Button, "Remove")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::Remove(CLEO)]);

    members.show(MembersScreen {
        members: admin_screen().members[..3].to_vec(),
        notice: Some("Member removed.".into()),
        ..admin_screen()
    });
    harness.run();
    harness.get_by_label("Member removed.");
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
        .get_by_label("Your devices stop syncing this workspace.");
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Confirm")
        .get_by_role_and_label(accesskit::Role::Button, "Leave")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::Leave]);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn solo_owner_hides_leave_and_multi_member_owner_transfers_first() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());

    // Solo owner of a personal workspace: Leave workspace stays hidden.
    members.show(MembersScreen {
        you: Some(Role::Owner),
        your_name: Some(String::new()),
        members: vec![MemberEntry {
            you: true,
            ..member(
                Id([1; 16]),
                "You, owner, 1 device",
                Role::Owner,
                vec![],
                false,
            )
        }],
        invite_roles: vec![Role::Admin, Role::Editor, Role::Viewer],
        may_leave: false,
        ..MembersScreen::default()
    });
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();
    assert!(
        harness
            .query_by_label("Make another member the owner first.")
            .is_none(),
        "a solo owner sees no transfer-before-leaving notice"
    );
    assert!(
        harness.query_by_label("Leave workspace").is_none(),
        "a solo owner sees no Leave workspace card"
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Once another member joins, the notice shows and Make owner lives in the role menu.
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
    harness.run();
    harness.get_by_label("Make another member the owner first.");

    // Owner can invite Admin from the invite role dropdown.
    harness
        .get_by_role_and_label(accesskit::Role::ComboBox, "Invite role")
        .click();
    harness.run();
    harness.get_by_role_and_label(accesskit::Role::MenuItem, "Admin");
    harness
        .get_by_role_and_label(accesskit::Role::MenuItem, "Editor")
        .click();
    harness.run();

    // Transfer ownership through Ben's role dropdown.
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Account 02020202, editor, 1 device")
        .get_by_role_and_label(accesskit::Role::ComboBox, "Role")
        .click();
    harness.run();
    harness.get_by_role_and_label(accesskit::Role::MenuItem, "Admin");
    harness
        .get_by_role_and_label(accesskit::Role::MenuItem, "Make owner")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Confirm")
        .get_by_role_and_label(accesskit::Role::Button, "Make owner")
        .click();
    harness.run();
    assert_eq!(members.taken(), vec![MembersAction::TransferOwner(BEN)]);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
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
        invite_roles: admin.invite_roles,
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
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn taking_a_member_off_a_folder_says_what_they_lose_and_a_returning_grant_warns() {
    let app_data = tempfile::tempdir().unwrap();
    let members = Arc::new(FakeMembers::default());
    members.show(folders_screen());
    let mut harness = harness(app_data.path(), members.clone());
    members.taken();

    let restricted = harness.get_by_role_and_label(accesskit::Role::Group, "Restricted folders");
    restricted
        .get_by_role_and_label(accesskit::Role::Group, "Pay")
        .get_by_role_and_label(accesskit::Role::Button, "Remove access")
        .click();
    harness.run();
    assert!(members.taken().is_empty(), "it asks first");
    harness.get_by_label_contains("can’t read new changes.");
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

    // Picking a returning candidate from Add member shows the security alert before granting.
    harness
        .get_by_role_and_label(accesskit::Role::Group, "Pay")
        .get_by_role_and_label(accesskit::Role::Button, "Add member")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::MenuItem, "Account 03030303")
        .click();
    harness.run();
    harness.get_by_role_and_label(
        accesskit::Role::Alert,
        "Had access before. Granted again, it can read what was written while it was away.",
    );

    // Restricting a new folder works from the clean input row.
    harness
        .get_by_role_and_label(accesskit::Role::TextInput, "Folder to restrict")
        .scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::TextInput, "Folder to restrict")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::TextInput, "Folder to restrict")
        .type_text("Private");
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Button, "Restrict")
        .scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::Button, "Restrict")
        .click();
    harness.run();
    assert_eq!(
        members.taken(),
        vec![MembersAction::Restrict("Private".into())]
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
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
        .get_by_role_and_label(accesskit::Role::Button, "Add member")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(accesskit::Role::MenuItem, "Account 03030303")
        .click();
    harness.run();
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
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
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
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}
