//! Clicks through the packaged Noura and compares pictures of its screens.
//! docs/finished-app-tests.md explains how to run it.

mod gallery;
mod home;
mod journeys;
mod model;
mod noura;
mod pictures;
#[cfg(target_os = "macos")]
mod quiet;

use std::{path::PathBuf, process::ExitCode, time::Instant};

use home::Home;
use noura::{Noura, Result, Start};
use pictures::Pictures;

const HELP: &str = "\
finished-app run <where> [names]     run the journeys and compare the pictures
finished-app approve [names]         approve the last run's pictures
finished-app approve --run <run> [names]
                                     approve the pictures that run of CI drew
finished-app try <where> [new|empty] open a workspace, a new profile or an empty
                                     workspace, and do what each line says: read, click <selector>,
                                     type <text>, picture <file> or restart

<where> is:
  --copy <folder>      a test copy on this Mac, with its own start.sh and home
  --app <program>      the installed app, only on a computer CI throws away
  --plugins <folder>   the plugin files of the release
  --version <version>  the app's version
  --over <folder>      files to lay over Noura's app data, such as a broken
                       plugin, to see that the tests find it

Names are `journeys`, one journey, `pictures`, or one look of them, such as
`pictures/dark`. Without a name, everything runs.";

fn main() -> ExitCode {
    match start(std::env::args().skip(1).collect()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

/// Take `--name value` out of `arguments`.
fn option(arguments: &mut Vec<String>, name: &str) -> Option<String> {
    let at = arguments.iter().position(|argument| argument == name)?;
    arguments.remove(at);
    (at < arguments.len()).then(|| arguments.remove(at))
}

fn start(mut arguments: Vec<String>) -> Result<bool> {
    if arguments.is_empty() {
        return Err(HELP.to_owned());
    }
    let command = arguments.remove(0);
    let crate_folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = crate_folder.join("target/finished-app");
    // Linux in CI draws with Mesa's software driver, the same on every
    // computer. A Mac compares only with pictures it drew itself.
    let pictures = Pictures::new(
        crate_folder.join("pictures").join(std::env::consts::OS),
        out.join("pictures"),
    );
    match command.as_str() {
        "approve" => {
            let pictures = match option(&mut arguments, "--run") {
                Some(run) => {
                    let from = crate_folder.join("target/ci").join(&run);
                    download(&run, &from)?;
                    Pictures::new(crate_folder.join("pictures/linux"), from.join("pictures"))
                }
                None => pictures,
            };
            let count = pictures.approve(&arguments)?;
            println!("Approved {count} pictures.");
            Ok(count > 0)
        }
        "run" => {
            let mut noura = place(&mut arguments, &out)?;
            run(&mut noura, &pictures, &out, &arguments)
        }
        "try" => {
            let mut noura = place(&mut arguments, &out)?;
            noura.clock = option(&mut arguments, "--clock").and_then(|clock| clock.parse().ok());
            if arguments.iter().any(|argument| argument == "new") {
                noura.home.empty().map_err(|error| error.to_string())?;
                noura.open()?;
            } else if arguments.iter().any(|argument| argument == "empty") {
                journeys::workspace(&mut noura, &home::PLUGINS, &[])?;
            } else {
                journeys::workspace(&mut noura, &home::PLUGINS, journeys::FILES)?;
            }
            let model = model::start()?;
            let start = Instant::now();
            for line in std::io::stdin().lines().map_while(std::io::Result::ok) {
                if let Err(problem) = attempt(&mut noura, &line.replace("{model}", &model)) {
                    println!("{problem}");
                }
                eprintln!("{:.2} {line}", start.elapsed().as_secs_f32());
            }
            noura.quit().map(|()| true)
        }
        _ => Err(HELP.to_owned()),
    }
}

/// Get what the Linux job of a run in CI drew.
fn download(run: &str, to: &std::path::Path) -> Result {
    let _ = std::fs::remove_dir_all(to);
    let status = std::process::Command::new("gh")
        .args([
            "run",
            "download",
            run,
            "--name",
            "finished-app-Linux",
            "--dir",
        ])
        .arg(to)
        .status()
        .map_err(|error| format!("gh: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Run {run} has no pictures to download."))
    }
}

/// One line of `try`.
fn attempt(noura: &mut Noura, line: &str) -> Result {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    match word {
        "read" => noura.read().map(|read| println!("{read}")),
        "click" => noura.click(rest),
        "type" => noura.type_text(rest),
        "press" => match rest {
            "Enter" => noura.press(xa11y::Key::Enter),
            "Escape" => noura.press(xa11y::Key::Escape),
            "Right" => noura.press(xa11y::Key::ArrowRight),
            "word" => noura.select_word(),
            key => noura.shortcut(key.chars().next().ok_or("press what?")?),
        },
        "wait" => {
            std::thread::sleep(std::time::Duration::from_millis(
                rest.parse().unwrap_or(500),
            ));
            Ok(())
        }
        "say" => {
            println!("{rest}");
            Ok(())
        }
        "count" => noura
            .names(rest)
            .map(|found| println!("{} {rest}", found.len())),
        "file" => {
            let path = noura.home.workspace_folder().join(rest);
            let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
            println!("{text}");
            Ok(())
        }
        "picture" => pictures::save(noura, rest.as_ref()),
        "restart" => noura.restart(),
        _ => Err("read, click <selector>, type <text>, picture <file> or restart".to_owned()),
    }
}

/// The copy the arguments name, not started yet.
fn place(arguments: &mut Vec<String>, out: &std::path::Path) -> Result<Noura> {
    let copy = option(arguments, "--copy");
    let app = option(arguments, "--app");
    let plugins = option(arguments, "--plugins").ok_or(HELP)?;
    let version = option(arguments, "--version").ok_or(HELP)?;
    let over = option(arguments, "--over").map(PathBuf::from);
    let (start, home) = match (copy, app) {
        #[cfg(target_os = "macos")]
        (Some(copy), None) => {
            let copy = std::path::absolute(copy).map_err(|error| error.to_string())?;
            (Start::Copy(copy.clone()), copy.join("home"))
        }
        (None, Some(app)) => {
            if std::env::var_os("CI").is_none() {
                return Err(
                    "--app moves the real pointer and may use the real profile, so it \
                    runs only in CI. Use --copy on your own Mac."
                        .to_owned(),
                );
            }
            (Start::Installed(app.into()), home::throwaway(out)?)
        }
        _ => return Err(HELP.to_owned()),
    };
    Ok(Noura::new(
        start,
        Home::new(home, plugins.into(), version, over)?,
    ))
}

fn run(
    noura: &mut Noura,
    pictures: &Pictures,
    out: &std::path::Path,
    names: &[String],
) -> Result<bool> {
    let _ = std::fs::remove_dir_all(out);
    std::fs::create_dir_all(out).map_err(|error| error.to_string())?;
    // Nothing from an earlier run stays, its plugins included.
    noura.home.empty().map_err(|error| error.to_string())?;
    let chosen = |name: &str| {
        let part = if name.contains('/') {
            "pictures"
        } else {
            "journeys"
        };
        names.is_empty()
            || names.iter().any(|n| n == part)
            || names
                .iter()
                .any(|n| n == name || name.starts_with(&format!("{n}/")))
    };
    let start = Instant::now();
    let mut problems = Vec::new();
    let mut count = 0;
    let mut report = |name: &str, noura: &mut Noura, started: Instant, found: Vec<String>| {
        count += 1;
        let word = if found.is_empty() { "ok" } else { "FAILED" };
        println!("{word:6} {name} ({:.1} s)", started.elapsed().as_secs_f32());
        for problem in &found {
            println!("       {problem}");
        }
        problems.extend(found);
        if let Err(problem) = noura.quit() {
            println!("       {problem}");
            problems.push(problem);
        }
    };
    for (name, journey) in journeys::ALL {
        if !chosen(name) {
            continue;
        }
        let started = Instant::now();
        let found = journey(noura).err().inspect(|_| {
            // What was on screen when it went wrong.
            if noura.is_open() {
                let shown = noura.read().unwrap_or_default();
                let _ = std::fs::write(out.join(format!("{name}.txt")), shown);
                let _ = pictures::save(noura, &out.join(format!("{name}.png")));
            }
            let _ = std::fs::copy(noura.home.log(), out.join(format!("{name}.log")));
        });
        report(name, noura, started, found.into_iter().collect());
    }
    for look in &gallery::LOOKS {
        let name = format!("pictures/{}", look.name);
        if chosen(&name) {
            let started = Instant::now();
            let found = gallery::draw(noura, pictures, look);
            report(&name, noura, started, found);
        }
    }
    if count == 0 {
        return Err(format!("There is no journey named {}.", names.join(" or ")));
    }
    println!(
        "{count} parts, {} problems, {:.0} s. Pictures and problems: {}",
        problems.len(),
        start.elapsed().as_secs_f32(),
        out.display()
    );
    Ok(problems.is_empty())
}
