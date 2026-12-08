//! A plugin's view of the links around the file you're looking at, through
//! the app: the probe's Links page reads the active file and its links,
//! draws again when you switch tabs or windows, turns a mention into a
//! link, and opens a file at a range or its own page in the side panel.

use crate::support::{self, Fixture, plugins, settle};
use app_core::{App, OpenAs, TabId};

const LINKS: &str = "plugin:probe:links";
const ALL: [&str; 3] = [
    "name = \"workspace-read\"",
    "name = \"views\"",
    "name = \"link-mentions\"",
];

fn fixture() -> Fixture {
    Fixture::new(&[
        ("Garden.md", b"Beds.\n"),
        ("Notes/Plan.md", b"Plant [[Garden]] soon.\n"),
        ("Diary.md", b"The garden grew.\n"),
    ])
}

fn texts(app: &App) -> Vec<String> {
    plugins::texts(app, LINKS).expect("the Links page draws")
}

fn first_line(app: &App) -> String {
    texts(app).first().cloned().unwrap_or_default()
}

/// Wait until the Links page says it looks at `path`, or at nothing.
fn wait_for_active(app: &mut App, path: Option<&str>) {
    let line = format!("active {}", path.unwrap_or("-"));
    plugins::wait_until(app, &line, |app| first_line(app) == line);
}

fn events(app: &App) -> Vec<String> {
    plugins::texts(app, "plugin:probe:events").expect("the events page draws")
}

fn tab_of(app: &App, path: &str) -> TabId {
    app.tabs()
        .iter()
        .find(|tab| tab.file().is_some_and(|file| file.relative_path == path))
        .map(app_core::Tab::id)
        .expect("the file has a tab")
}

fn probe_app(fixture: &Fixture, capabilities: &[&str]) -> Option<(App, plugins::PluginFolder)> {
    let folder = plugins::folder_for("probe_plugin", "probe", capabilities)?;
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "probe");
    Some((app, folder))
}

#[test]
fn the_page_shows_the_links_of_the_file_youre_looking_at_and_follows_your_tabs() {
    let fixture = fixture();
    let Some((mut app, _folder)) = probe_app(&fixture, &ALL) else {
        return;
    };
    assert_eq!(texts(&app), ["active -"]);

    app.open_file("Garden.md", OpenAs::Kept);
    wait_for_active(&mut app, Some("Garden.md"));
    let revision = |path: &str| {
        app.workspace()
            .unwrap()
            .read_item_at(path)
            .unwrap()
            .revision
    };
    assert_eq!(
        texts(&app),
        [
            "active Garden.md".to_owned(),
            format!(
                "backlink Notes/Plan.md title Plan revision {}",
                revision("Notes/Plan.md")
            ),
            "link body range 6-16 snippet Plant [[[Garden]]] soon.".to_owned(),
            format!(
                "mentioned Diary.md title Diary revision {}",
                revision("Diary.md")
            ),
            "mention garden range 4-10 snippet The [garden] grew.".to_owned(),
            "complete true".to_owned(),
        ]
    );

    // A page's tab, the plugin's own included, leaves it as it was.
    app.open_file("Notes/Plan.md", OpenAs::Kept);
    wait_for_active(&mut app, Some("Notes/Plan.md"));
    assert!(
        texts(&app).contains(
            &"outgoing Garden fragment - path Garden.md title Garden embed false body range 6-16"
                .to_owned()
        )
    );
    app.open_page(LINKS, OpenAs::Kept);
    settle(&mut app);
    assert_eq!(first_line(&app), "active Notes/Plan.md");

    // Switching to another file tab changes it.
    app.activate_tab(tab_of(&app, "Garden.md"));
    wait_for_active(&mut app, Some("Garden.md"));

    // Closing it falls back to the file tab you activated before.
    app.close_tab(tab_of(&app, "Garden.md"));
    wait_for_active(&mut app, Some("Notes/Plan.md"));
    app.close_tab(tab_of(&app, "Notes/Plan.md"));
    wait_for_active(&mut app, None);
}

#[test]
fn the_window_you_used_last_says_which_file_youre_looking_at() {
    let fixture = fixture();
    let Some((mut app, _folder)) = probe_app(&fixture, &ALL) else {
        return;
    };
    app.open_file("Garden.md", OpenAs::Kept);
    app.window_used();
    wait_for_active(&mut app, Some("Garden.md"));

    let mut other = app.new_window().expect("a second window opens");
    other.open_file("Diary.md", OpenAs::Kept);
    other.window_used();
    settle(&mut other);
    wait_for_active(&mut app, Some("Diary.md"));

    app.window_used();
    wait_for_active(&mut app, Some("Garden.md"));
}

#[test]
fn a_press_turns_a_mention_into_a_link_on_disk_and_the_page_shows_it() {
    let fixture = fixture();
    let Some((mut app, _folder)) = probe_app(&fixture, &ALL) else {
        return;
    };
    app.open_file("Garden.md", OpenAs::Kept);
    wait_for_active(&mut app, Some("Garden.md"));

    app.press_plugin_button(LINKS, "link-first-mention");
    settle(&mut app);

    assert_eq!(fixture.read("Diary.md"), b"The [[Garden|garden]] grew.\n");
    let revision = app
        .workspace()
        .unwrap()
        .read_item_at("Diary.md")
        .unwrap()
        .revision;
    assert_eq!(events(&app), [format!("links linked Diary.md {revision}")]);
    plugins::wait_until(&mut app, "the page shows the new backlink", |app| {
        texts(app)
            .contains(&"link body range 4-21 snippet The [[[Garden|garden]]] grew.".to_owned())
    });
    assert!(!texts(&app).iter().any(|line| line.starts_with("mentioned")));
}

#[test]
fn without_link_mentions_a_press_writes_nothing() {
    let fixture = fixture();
    let Some((mut app, _folder)) =
        probe_app(&fixture, &["name = \"workspace-read\"", "name = \"views\""])
    else {
        return;
    };
    app.open_file("Garden.md", OpenAs::Kept);
    wait_for_active(&mut app, Some("Garden.md"));

    app.press_plugin_button(LINKS, "link-first-mention");
    settle(&mut app);

    assert_eq!(
        events(&app),
        ["links error capability-not-declared link-mentions"]
    );
    assert_eq!(fixture.read("Diary.md"), b"The garden grew.\n");
}

#[test]
fn a_press_opens_a_file_at_a_range_and_a_page_in_the_side_panel() {
    let fixture = fixture();
    let Some((mut app, _folder)) = probe_app(&fixture, &ALL) else {
        return;
    };
    app.open_page(LINKS, OpenAs::Kept);
    settle(&mut app);

    app.press_plugin_button(LINKS, "open-file:Notes/Plan.md:6-16:new-tab");
    settle(&mut app);

    let tab = app.active_tab().expect("a tab shows");
    assert_eq!(
        tab.file().map(|file| file.relative_path.as_str()),
        Some("Notes/Plan.md")
    );
    let tab = tab.id();
    let range = app.take_note_reveal(tab).expect("the note shows the range");
    assert_eq!(&app.note(tab).unwrap().text()[range], "[[Garden]]");

    app.press_plugin_button(LINKS, "open-side-page:events");
    settle(&mut app);
    assert_eq!(
        app.active_side_tab().and_then(app_core::Tab::page_id),
        Some("plugin:probe:events")
    );

    // A path where no file is says so in the window, as a link to a
    // missing note does.
    app.press_plugin_button(LINKS, "open-file:Gone.md:-:preview");
    settle(&mut app);
    assert_eq!(
        support::notice(&app).map(|(title, _)| title),
        Some("Couldn't open \u{201c}Gone\u{201d}".to_owned())
    );
    assert_eq!(
        events(&app),
        ["links open ok", "links open ok", "links open ok"]
    );
}
