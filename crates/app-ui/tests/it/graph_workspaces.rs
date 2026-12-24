//! Believable workspaces for the Graph page's pictures: a weekend trip of
//! 12 files, a small design studio's 150, and five years of someone's
//! 2,000 notes, tasks, projects and events.

use std::fmt::Write as _;

use crate::support::scenes::Stage;

/// A repeatable stream of numbers.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, count: usize) -> usize {
        ((self.roll() * count as f64) as usize).min(count.saturating_sub(1))
    }

    /// A place below `count`, far more often an early one.
    fn early(&mut self, count: usize) -> usize {
        ((self.roll().powf(2.6) * count as f64) as usize).min(count.saturating_sub(1))
    }

    fn chance(&mut self, part: f64) -> bool {
        self.roll() < part
    }
}

struct File {
    folder: String,
    title: String,
    kind: &'static str,
    id: String,
    links: Vec<String>,
    project: Option<String>,
}

#[derive(Default)]
struct Files(Vec<File>);

impl Files {
    fn add(&mut self, kind: &'static str, folder: &str, title: &str) -> usize {
        if let Some(known) = self.0.iter().position(|file| file.title == title) {
            return known;
        }
        const LETTERS: &[u8] = b"0123456789abcdefghjkmnpqrstvwxyz";
        let mut number = self.0.len();
        let mut end = String::new();
        for _ in 0..6 {
            end.insert(0, LETTERS[number % 32] as char);
            number /= 32;
        }
        self.0.push(File {
            folder: folder.to_owned(),
            title: title.to_owned(),
            kind,
            id: format!("{kind}_01jbcdefghjkmnpqrstv{end}"),
            links: Vec::new(),
            project: None,
        });
        self.0.len() - 1
    }

    fn link(&mut self, from: usize, to: usize) {
        if from != to {
            let title = self.0[to].title.clone();
            if !self.0[from].links.contains(&title) {
                self.0[from].links.push(title);
            }
        }
    }

    fn write(self, stage: &Stage) {
        for file in self.0 {
            let mut text = format!("---\nid: {}\ntype: {}\n", file.id, file.kind);
            match file.kind {
                "task" => text.push_str("status: open\n"),
                "project" => text.push_str("status: active\n"),
                "event" => text
                    .push_str("start: 2026-11-24T10:00:00-05:00\nend: 2026-11-24T11:00:00-05:00\n"),
                _ => {}
            }
            if let Some(project) = file.project {
                let _ = writeln!(text, "project: {project}");
            }
            let _ = write!(
                text,
                "created: 2026-11-02T10:00:00Z\nupdated: 2026-11-20T16:30:00Z\n---\n# {}\n\n",
                file.title
            );
            if file.title == "Sitemap" {
                text.push_str(
                    "Five pages, no more. Everything else becomes a section of one of them.\n\n\
                     1. Home\n2. Work\n3. About\n4. Journal\n5. Contact\n\n## Belongs with\n\n",
                );
            }
            for link in &file.links {
                let _ = writeln!(text, "- [[{link}]]");
            }
            let folder = match file.kind {
                "project" => format!("{}/{}", file.folder, file.title),
                _ => file.folder,
            };
            stage.write(&format!("{folder}/{}.md", file.title), &text);
        }
    }
}

/// Twelve files about a trip.
pub fn small() -> Stage {
    let mut files = Files::default();
    let trip = files.add("project", "Projects", "Lisbon in May");
    let notes = [
        "Where to eat",
        "Alfama walk",
        "Packing list",
        "Day trip to Sintra",
        "Things Marta said",
    ]
    .map(|title| files.add("note", "Trip", title));
    let tasks = ["Book the train to Sintra", "Renew passport"]
        .map(|title| files.add("task", "Tasks", title));
    let flight = files.add("event", "Events", "Flight to Lisbon");
    let dinner = files.add("event", "Events", "Dinner with Marta");
    let sourdough = files.add("note", "Kitchen", "Sourdough");
    let starter = files.add("note", "Kitchen", "Feeding the starter");
    for note in &notes[..4] {
        files.link(*note, trip);
    }
    files.link(notes[4], notes[0]);
    files.link(notes[4], notes[1]);
    files.link(notes[1], notes[0]);
    files.link(tasks[0], notes[3]);
    for task in tasks {
        files.0[task].project = Some(files.0[trip].id.clone());
    }
    files.link(flight, trip);
    files.link(flight, notes[2]);
    files.link(dinner, notes[0]);
    files.link(dinner, notes[4]);
    files.link(sourdough, starter);
    let stage = Stage::workspace("Home");
    files.write(&stage);
    stage
}

/// A design studio with about 150 files.
pub fn medium() -> Stage {
    let mut dice = Dice(0x51_7c_c1_b7_27_22_0a_95);
    let mut files = Files::default();
    type Client = (
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
    );
    let clients: [Client; 6] = [
        (
            "Harbour Bakery rebrand",
            &[
                "Bakery brief",
                "Logo directions",
                "Paper bag sizes",
                "Menu typography",
                "Signage quotes",
                "Colour from flour",
                "Shopfront photos",
                "Brand voice",
                "Launch week plan",
            ],
            &[
                "Send bag proofs",
                "Pick the sign maker",
                "Redraw the wordmark",
                "Export logo files",
            ],
            &["Bakery kickoff", "Tasting and review"],
        ),
        (
            "Website relaunch",
            &[
                "Sitemap",
                "Homepage copy",
                "Case study outline",
                "Image sizes",
                "Accessibility notes",
                "Old site audit",
                "Type specimens",
                "Launch checklist",
                "Performance budget",
                "Contact page",
            ],
            &[
                "Write the about page",
                "Compress case study images",
                "Fix the footer links",
                "Check contrast in dark mode",
                "Move the redirects",
            ],
            &["Launch day", "Copy review"],
        ),
        (
            "Field guide to moss",
            &[
                "Moss species list",
                "Illustration style",
                "Chapter outline",
                "Printer quotes",
                "Paper samples",
                "Interview with Anouk",
                "Page grid",
                "Cover sketches",
                "Glossary of moss",
            ],
            &[
                "Scan the sketchbook",
                "Ask the printer about bleed",
                "Draft chapter two",
            ],
            &["Walk with Anouk", "Print proof day"],
        ),
        (
            "Clinic wayfinding",
            &[
                "Clinic floor plan",
                "Sign heights",
                "Icons for wards",
                "Patient interviews",
                "Colour blindness tests",
                "Material board",
                "Arrow studies",
            ],
            &[
                "Measure the east corridor",
                "Order acrylic samples",
                "Test arrows with patients",
            ],
            &["Site visit", "Clinic workshop"],
        ),
        (
            "Spring type workshop",
            &[
                "Workshop outline",
                "Letterforms by hand",
                "Room and supplies",
                "Student handout",
                "Exercise ideas",
                "Feedback from last year",
            ],
            &["Buy brush pens", "Print the handouts", "Confirm the room"],
            &["Type workshop"],
        ),
        (
            "Studio admin",
            &[
                "Rates",
                "Contract template",
                "Insurance",
                "Software we pay for",
                "How we invoice",
                "Hiring notes",
            ],
            &[
                "Renew insurance",
                "Send November invoices",
                "Cancel the old printer lease",
            ],
            &["Bookkeeping hour"],
        ),
    ];
    let shared = [
        "Studio principles",
        "Reading list",
        "Colour theory",
        "Grids",
        "Things we learned",
        "Printers we like",
        "Type pairings",
        "People",
    ]
    .map(|title| files.add("note", "Library", title));
    let mut all_notes = Vec::new();
    for (project, notes, tasks, events) in clients {
        let hub = files.add("project", "Projects", project);
        let notes: Vec<usize> = notes
            .iter()
            .map(|title| files.add("note", project, title))
            .collect();
        for (index, note) in notes.iter().enumerate() {
            if index == 0 || dice.chance(0.66) {
                files.link(*note, hub);
            } else {
                files.link(*note, notes[dice.below(index)]);
            }
            if index > 0 && dice.chance(0.5) {
                files.link(*note, notes[dice.early(index)]);
            }
            if dice.chance(0.24) {
                files.link(*note, shared[dice.below(shared.len())]);
            }
        }
        for task in tasks {
            let task = files.add("task", "Tasks", task);
            files.0[task].project = Some(files.0[hub].id.clone());
            if dice.chance(0.55) {
                files.link(task, notes[dice.below(notes.len())]);
            }
        }
        for event in events {
            let event = files.add("event", "Events", event);
            files.link(event, hub);
            files.link(event, notes[dice.below(notes.len())]);
        }
        all_notes.extend(notes);
    }
    files.link(shared[2], shared[6]);
    files.link(shared[3], shared[6]);
    files.link(shared[4], shared[0]);
    files.link(shared[1], shared[2]);
    files.link(shared[1], shared[3]);
    for day in 2..=20 {
        let note = files.add("note", "Journal", &format!("2026-11-{day:02}"));
        for _ in 0..dice.below(3) {
            files.link(note, all_notes[dice.below(all_notes.len())]);
        }
    }
    let garden = ["Balcony garden", "Tomatoes", "Compost", "What bees like"]
        .map(|title| files.add("note", "Garden", title));
    for note in &garden[1..] {
        files.link(*note, garden[0]);
    }
    let cats = files.add("note", "Home", "Vet for Biscuit");
    let food = files.add("note", "Home", "Biscuit's food");
    files.link(cats, food);
    for title in [
        "Gift ideas",
        "Wifi at the cabin",
        "Lyrics",
        "Bike sizes",
        "Dream about the lighthouse",
        "Quotes",
        "Recipe for dal",
        "Tax questions",
        "Podcasts",
        "Paint for the hallway",
        "Names for a boat",
        "Films to see",
        "Lost and found",
    ] {
        files.add("note", "Loose", title);
    }
    for (from, to) in [
        ("Homepage copy", "Tone of voice"),
        ("Rates", "Pricing survey"),
    ] {
        let from = files.add("note", "", from);
        files.0[from].links.push(to.to_owned());
    }
    let stage = Stage::workspace("Studio");
    files.write(&stage);
    stage
}

/// Five years of notes: about 2,000 files.
pub fn large() -> Stage {
    let mut dice = Dice(0x2f_6e_2b_1a_9d_44_c7_31);
    let mut files = Files::default();
    let topics: [(&str, usize); 26] = [
        ("Memory", 105),
        ("Cities", 95),
        ("Fermentation", 80),
        ("Typography", 90),
        ("Birds", 72),
        ("Rust", 84),
        ("Economics", 66),
        ("Sleep", 48),
        ("Bread", 58),
        ("Rivers", 54),
        ("Attention", 62),
        ("Ceramics", 44),
        ("Running", 40),
        ("Maps", 52),
        ("Music theory", 46),
        ("Japanese", 56),
        ("Gardening", 42),
        ("Film", 48),
        ("Bridges", 26),
        ("Tea", 24),
        ("Mushrooms", 30),
        ("Chess", 22),
        ("Knots", 14),
        ("Weather", 28),
        ("Letters", 18),
        ("Astronomy", 34),
    ];
    let angles = [
        "A short history of",
        "How to begin with",
        "Questions about",
        "Mistakes in",
        "Notes on",
        "The language of",
        "Tools for",
        "Patterns in",
        "A year of",
        "What I got wrong about",
        "The limits of",
        "Teaching",
        "Against",
        "The economics of",
        "Lessons from",
        "The craft of",
        "Slow",
        "Practice and",
        "Field notes on",
        "The science of",
        "Myths about",
        "Measuring",
        "Learning",
        "Everyday",
        "The future of",
        "Small",
    ];
    let subjects = [
        "habits",
        "materials",
        "light",
        "pace",
        "names",
        "edges",
        "failure",
        "repair",
        "rhythm",
        "scale",
        "seasons",
        "taste",
        "places",
        "teachers",
        "books",
        "rules",
        "first tries",
        "silence",
        "structure",
        "error",
        "routine",
        "friends",
    ];
    let mut hubs = Vec::new();
    let mut topic_notes: Vec<Vec<usize>> = Vec::new();
    let mut every = Vec::new();
    for (topic, count) in topics {
        let hub = files.add("note", topic, topic);
        let mut notes = vec![hub];
        while notes.len() < count {
            let title = if dice.chance(0.45) {
                format!(
                    "{} {}",
                    angles[dice.below(angles.len())],
                    topic.to_lowercase()
                )
            } else {
                format!("{topic} and {}", subjects[dice.below(subjects.len())])
            };
            let title = if files.0.iter().any(|file| file.title == title) {
                format!("{title}, {}", 2021 + dice.below(6))
            } else {
                title
            };
            let before = files.0.len();
            let note = files.add("note", topic, &title);
            if note < before {
                continue;
            }
            let early = notes[dice.early(notes.len())];
            files.link(note, early);
            for _ in 0..2 {
                if dice.chance(0.42) {
                    let other = notes[dice.early(notes.len())];
                    files.link(note, other);
                }
            }
            notes.push(note);
        }
        hubs.push(hub);
        every.extend(notes.iter().copied());
        topic_notes.push(notes);
    }
    // Topics touch a few others, mostly the same ones each time.
    for (index, notes) in topic_notes.iter().enumerate() {
        for _ in 0..notes.len() / 9 {
            let other = (index + 1 + dice.early(6)) % topic_notes.len();
            let from = notes[dice.below(notes.len())];
            let to = topic_notes[other][dice.early(topic_notes[other].len())];
            files.link(from, to);
        }
    }
    let projects = [
        "Kitchen renovation",
        "Essay on attention",
        "Marathon in October",
        "River map",
        "Learn to throw bowls",
        "Bird box for the yard",
        "Move to the new flat",
        "Family cookbook",
        "Typeface for Nana",
        "Garden shed",
        "Short film",
        "Course on memory",
    ];
    let verbs = [
        "Call about",
        "Draft",
        "Order",
        "Sketch",
        "Review",
        "Finish",
        "Measure",
        "Plan",
        "Share",
        "Book",
    ];
    let things = [
        "the first version",
        "materials",
        "the budget",
        "a second opinion",
        "photos",
        "the schedule",
        "the next step",
        "the space",
        "the notes",
        "the last details",
        "parts",
        "the outline",
    ];
    for (index, project) in projects.iter().enumerate() {
        let hub = files.add("project", "Projects", project);
        let id = files.0[hub].id.clone();
        let topic = &topic_notes[(index * 5) % topic_notes.len()];
        files.link(hub, topic[0]);
        for _ in 0..8 + dice.below(16) {
            let title = format!(
                "{} {} for {}",
                verbs[dice.below(verbs.len())],
                things[dice.below(things.len())],
                project.to_lowercase()
            );
            let task = files.add("task", "Tasks", &title);
            files.0[task].project = Some(id.clone());
            if dice.chance(0.2) {
                files.link(task, topic[dice.early(topic.len())]);
            }
        }
        for event in ["Kickoff", "Check-in", "Deadline"]
            .iter()
            .take(1 + dice.below(3))
        {
            let event = files.add("event", "Events", &format!("{event}: {project}"));
            files.link(event, hub);
        }
    }
    for year in 2024..=2026 {
        for month in 1..=12 {
            for _ in 0..5 {
                let day = 1 + dice.below(28);
                let note = files.add("note", "Journal", &format!("{year}-{month:02}-{day:02}"));
                for _ in 0..dice.below(3) {
                    let to = every[dice.below(every.len())];
                    files.link(note, to);
                }
            }
        }
    }
    let loose = [
        "Quote", "Idea", "Address", "Receipt", "Recipe", "Dream", "Link", "Draft", "List",
    ];
    for number in 0..170 {
        files.add(
            if number % 9 == 0 { "task" } else { "note" },
            "Loose",
            &format!(
                "{} {}",
                loose[number % loose.len()],
                number / loose.len() + 1
            ),
        );
    }
    let stage = Stage::workspace("Commonplace");
    files.write(&stage);
    stage
}
