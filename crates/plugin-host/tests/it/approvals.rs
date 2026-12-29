//! Seam 3: what an update adds to a plugin's capabilities, what a plugin
//! may use once you approved some of them, and revoking one capability,
//! host, target or read-only tool at a time.

use plugin_host::{Capability, Grant};

fn network(hosts: &[&str]) -> Capability {
    Capability::Network {
        hosts: hosts.iter().map(|host| (*host).to_owned()).collect(),
    }
}

fn commands(targets: &[&str]) -> Capability {
    Capability::Commands {
        targets: targets.iter().map(|target| (*target).to_owned()).collect(),
    }
}

fn tools(read_only: &[&str]) -> Capability {
    Capability::Tools {
        read_only: read_only.iter().map(|tool| (*tool).to_owned()).collect(),
    }
}

#[test]
fn an_update_adds_the_capabilities_hosts_and_targets_the_installed_build_lacks() {
    let installed = [
        Capability::Views,
        network(&["api.example.com"]),
        commands(&["tasks"]),
    ];
    let update = [
        Capability::Views,
        Capability::WorkspaceRead,
        network(&["api.example.com", "tiles.example.com"]),
        commands(&["projects/create", "tasks"]),
    ];

    assert_eq!(
        Capability::added(&installed, &update),
        [
            Capability::WorkspaceRead,
            network(&["tiles.example.com"]),
            commands(&["projects/create"]),
        ]
    );
}

#[test]
fn an_update_that_only_removes_adds_nothing() {
    let installed = [
        Capability::Views,
        Capability::WorkspaceRead,
        network(&["api.example.com", "tiles.example.com"]),
        commands(&["tasks"]),
    ];
    let update = [
        Capability::Views,
        network(&["api.example.com"]),
        commands(&[]),
    ];

    assert!(Capability::added(&installed, &update).is_empty());
}

#[test]
fn a_plugin_may_use_only_what_it_declares_and_you_approved() {
    let declared = [
        Capability::Views,
        Capability::WorkspaceRead,
        network(&["api.example.com", "tiles.example.com"]),
        commands(&["projects", "tasks"]),
    ];
    let approved = [
        Capability::Views,
        Capability::Tools {
            read_only: Vec::new(),
        },
        network(&["tiles.example.com", "other.example.com"]),
        commands(&["tasks"]),
    ];

    assert_eq!(
        Capability::granted(&declared, &approved),
        [
            Capability::Views,
            network(&["tiles.example.com"]),
            commands(&["tasks"]),
        ]
    );
}

#[test]
fn approving_merges_hosts_and_targets_into_what_you_approved() {
    let mut approved = vec![Capability::Views, network(&["api.example.com"])];

    Capability::approve(
        &mut approved,
        &[
            network(&["tiles.example.com"]),
            commands(&["tasks"]),
            Capability::Views,
        ],
    );

    assert_eq!(
        approved,
        [
            Capability::Views,
            network(&["api.example.com", "tiles.example.com"]),
            commands(&["tasks"]),
        ]
    );
}

#[test]
fn revoking_takes_away_one_capability_host_or_target() {
    let mut approved = vec![
        Capability::Views,
        Capability::WorkspaceRead,
        network(&["api.example.com", "tiles.example.com"]),
        commands(&["projects", "tasks"]),
    ];

    Capability::revoke(&mut approved, &Grant::Host("api.example.com".into()));
    Capability::revoke(&mut approved, &Grant::Target("tasks".into()));
    Capability::revoke(&mut approved, &Grant::Capability("workspace-read".into()));

    assert_eq!(
        approved,
        [
            Capability::Views,
            network(&["tiles.example.com"]),
            commands(&["projects"]),
        ]
    );

    // The last host takes the network capability with it; a command
    // capability without targets still adds commands.
    Capability::revoke(&mut approved, &Grant::Host("tiles.example.com".into()));
    Capability::revoke(&mut approved, &Grant::Target("projects".into()));
    assert_eq!(approved, [Capability::Views, commands(&[])]);
}

#[test]
fn each_host_and_target_is_its_own_grant_with_a_plain_description() {
    let grants: Vec<(Grant, String)> = [
        Capability::WorkspaceRead,
        network(&["api.example.com", "tiles.example.com"]),
        commands(&["tasks", "projects/create"]),
        Capability::InboxSections,
        Capability::Settings,
        Capability::Tools {
            read_only: Vec::new(),
        },
    ]
    .iter()
    .flat_map(Capability::grants)
    .collect();

    assert_eq!(
        grants,
        [
            (
                Grant::Capability("workspace-read".into()),
                "Read the files and folders in your workspace.".into()
            ),
            (
                Grant::Host("api.example.com".into()),
                "Connect to api.example.com.".into()
            ),
            (
                Grant::Host("tiles.example.com".into()),
                "Connect to tiles.example.com.".into()
            ),
            (
                Grant::Capability("commands".into()),
                "Add commands to search and let other plugins run them.".into()
            ),
            (
                Grant::Target("tasks".into()),
                "Run the commands the tasks plugin offers.".into()
            ),
            (
                Grant::Target("projects/create".into()),
                "Run the create command of the projects plugin.".into()
            ),
            (
                Grant::Capability("inbox-sections".into()),
                "Add sections to the Files page.".into()
            ),
            (
                Grant::Capability("settings".into()),
                "Add a page to Settings.".into()
            ),
            (
                Grant::Capability("tools".into()),
                "Offer tools that AI assistants can use.".into()
            ),
        ]
    );
}

#[test]
fn an_update_that_names_a_new_read_only_tool_adds_only_that_tool() {
    let installed = [tools(&["list"])];

    assert_eq!(
        Capability::added(&installed, &[tools(&["delete", "list"])]),
        [tools(&["delete"])]
    );
    // A plugin that offered no tools before adds the whole capability.
    assert_eq!(
        Capability::added(&[Capability::Views], &[tools(&["list"])]),
        [tools(&["list"])]
    );
}

#[test]
fn an_update_that_drops_a_read_only_tool_adds_nothing() {
    let installed = [tools(&["get", "list"])];

    assert!(Capability::added(&installed, &[tools(&["list"])]).is_empty());
    assert!(Capability::added(&installed, &[tools(&[])]).is_empty());
}

#[test]
fn only_the_read_only_tools_you_approved_run_without_asking() {
    // The manifest claims `delete` too, which you never approved.
    let declared = [tools(&["delete", "list"])];
    let approved = [tools(&["list", "search"])];

    let granted = Capability::granted(&declared, &approved);
    assert_eq!(granted, [tools(&["list"])]);
    assert_eq!(Capability::read_only_tools(&granted), ["list"]);
    // Without the tools capability, nothing runs without asking.
    assert!(Capability::read_only_tools(&Capability::granted(&declared, &[])).is_empty());
}

#[test]
fn read_only_tools_merge_into_what_you_approved_and_revoke_one_at_a_time() {
    let mut approved = vec![tools(&["list"])];

    Capability::approve(&mut approved, &[tools(&["get", "list"])]);
    assert_eq!(approved, [tools(&["list", "get"])]);

    Capability::revoke(&mut approved, &Grant::ReadOnly("list".into()));
    assert_eq!(approved, [tools(&["get"])]);

    // The tools capability stays without read-only tools.
    Capability::revoke(&mut approved, &Grant::ReadOnly("get".into()));
    assert_eq!(approved, [tools(&[])]);
}

#[test]
fn each_read_only_tool_is_its_own_grant() {
    assert_eq!(
        tools(&["list", "get"]).grants(),
        [
            (
                Grant::Capability("tools".into()),
                "Offer tools that AI assistants can use.".into()
            ),
            (
                Grant::ReadOnly("list".into()),
                "Let AI use its “list” tool without asking you.".into()
            ),
            (
                Grant::ReadOnly("get".into()),
                "Let AI use its “get” tool without asking you.".into()
            ),
        ]
    );
}
