//! The words Orbs show that Noura, not the AI plugin, decides: how a run
//! stands, what it does now, where it runs, why an Orb waits for review
//! and what changed in what it may do. Every client takes them from here,
//! so a phone and the desktop say the same thing. They follow the Strings
//! table of the Orbs interface design.

mod triggers;

use jiff::{Timestamp, tz::TimeZone};
use serde_json::Value;
use workspace_format::orb::{ApprovalMode, Capabilities, EVERYTHING, RunStatus};

use crate::{Platform, grants::PauseReason, i18n::Lang};

pub use triggers::{schedule_in, words as trigger_words, words_in as trigger_words_in};

/// Why a routine can't be added yet, in English, French and Spanish: the
/// Orb has no instructions and no checklist.
pub(crate) const NOTHING_TO_DO: [&str; 3] = [
    "Tell this Orb what to do before you add a routine.",
    "Dites à cet Orb ce qu'il doit faire avant d'ajouter une routine.",
    "Dile a este Orb qué debe hacer antes de añadir una rutina.",
];

/// The same for an Orb whose `Heartbeat.md` lists nothing, which its
/// scheduled runs follow instead of its instructions.
pub(crate) const EMPTY_HEARTBEAT: [&str; 3] = [
    "This Orb's Heartbeat note is empty. Add what to check, then add the routine.",
    "La note Heartbeat de cet Orb est vide. Ajoutez-y ce qu'il doit vérifier, puis la routine.",
    "La nota Heartbeat de este Orb está vacía. Añade qué debe revisar y luego la rutina.",
];

/// Beside the schedules of an Orb that has nothing to do.
pub(crate) const IDLE_ROUTINES: [&str; 3] = [
    "Schedules won't run until you tell this Orb what to do.",
    "Rien ne s'exécutera à l'heure prévue tant que vous n'aurez pas dit à cet Orb quoi faire.",
    "Nada se ejecutará a su hora hasta que le digas a este Orb qué hacer.",
];

/// The same while its `Heartbeat.md` lists nothing.
pub(crate) const IDLE_HEARTBEAT: [&str; 3] = [
    "Schedules won't run while this Orb's Heartbeat note is empty.",
    "Rien ne s'exécutera à l'heure prévue tant que la note Heartbeat de cet Orb est vide.",
    "Nada se ejecutará a su hora mientras la nota Heartbeat de este Orb esté vacía.",
];

/// A routine you typed that Noura can't read.
pub(crate) const UNREADABLE_ROUTINE: [&str; 3] = [
    "Noura can't read that. Try \"every day at 8:00\".",
    "Noura ne comprend pas cet horaire. Essayez « tous les jours à 8:00 ».",
    "Noura no entiende ese horario. Prueba con «todos los días a las 8:00».",
];

/// The ID of the place that is this device.
pub const THIS_DEVICE: &str = "this-device";

/// This device's name as a place a run runs: `This Mac`, `This PC` or
/// `This computer`.
pub fn this_device(platform: Platform) -> &'static str {
    this_device_in(platform, Lang::En)
}

/// Whether this device is an iPad rather than an iPhone, which only the
/// iOS app knows.
static TABLET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Name this device an iPad from now on.
pub fn name_tablet() {
    TABLET.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Beside a chat that stays on this device, because it holds text from a
/// restricted folder.
pub(crate) fn only_here(platform: Platform, lang: Lang) -> &'static str {
    match platform {
        Platform::Ios if TABLET.load(std::sync::atomic::Ordering::Relaxed) => lang.pick(
            "Only on this iPad",
            "Seulement sur cet iPad",
            "Solo en este iPad",
        ),
        Platform::Ios => lang.pick(
            "Only on this iPhone",
            "Seulement sur cet iPhone",
            "Solo en este iPhone",
        ),
        Platform::Android => lang.pick(
            "Only on this device",
            "Seulement sur cet appareil",
            "Solo en este dispositivo",
        ),
        Platform::MacOs | Platform::Windows | Platform::Linux => lang.pick(
            "Only on this computer",
            "Seulement sur cet ordinateur",
            "Solo en este equipo",
        ),
    }
}

/// The message `text` from this core, in `lang` and with this device named
/// for what it is: messages are written for a computer.
pub fn message_here(platform: Platform, lang: Lang, text: &str) -> String {
    let text = match platform {
        Platform::Ios | Platform::Android => crate::folder_sync::on_a_phone(text),
        _ => text,
    };
    let message = lang.message(text).into_owned();
    let device = match platform {
        Platform::Ios if TABLET.load(std::sync::atomic::Ordering::Relaxed) => "iPad",
        Platform::Ios => "iPhone",
        _ => return message,
    };
    [
        ("his computer", "his"),
        ("et ordinateur", "et"),
        ("ste equipo", "ste"),
    ]
    .iter()
    .fold(message, |message, (computer, this)| {
        message.replace(computer, &format!("{this} {device}"))
    })
}

/// This device's name localized for `lang`.
pub fn this_device_in(platform: Platform, lang: Lang) -> &'static str {
    match platform {
        Platform::MacOs => lang.pick("This Mac", "Ce Mac", "Este Mac"),
        Platform::Windows => lang.pick("This PC", "Ce PC", "Este PC"),
        Platform::Linux => lang.pick("This computer", "Cet ordinateur", "Este equipo"),
        Platform::Ios | Platform::Android => {
            lang.pick("This device", "Cet appareil", "Este dispositivo")
        }
    }
}

/// `This Mac`, `This PC` or `This computer` in the middle of a sentence.
pub(crate) fn this_device_in_a_sentence(platform: Platform) -> &'static str {
    this_device_in_a_sentence_in(platform, Lang::En)
}

pub(crate) fn this_device_in_a_sentence_in(platform: Platform, lang: Lang) -> &'static str {
    match platform {
        Platform::MacOs => lang.pick("this Mac", "ce Mac", "este Mac"),
        Platform::Windows => lang.pick("this PC", "ce PC", "este PC"),
        Platform::Linux => lang.pick("this computer", "cet ordinateur", "este equipo"),
        Platform::Ios | Platform::Android => {
            lang.pick("this device", "cet appareil", "este dispositivo")
        }
    }
}

/// A day as a sentence names it: `3 December`, with its year when it
/// isn't the year of `now`, in `zone`.
fn day(at: Timestamp, now: Timestamp, zone: &TimeZone, lang: Lang) -> String {
    let date = at.to_zoned(zone.clone()).date();
    if date.year() == now.to_zoned(zone.clone()).date().year() {
        lang.format_day_month(date.day(), date.month())
    } else {
        lang.format_day_month_year(date.day(), date.month(), date.year())
    }
}

/// Why an Orb waits for review, in one sentence (English default).
pub fn pause_reason(
    reason: &PauseReason,
    platform: Platform,
    now: Timestamp,
    zone: &TimeZone,
) -> String {
    pause_reason_in(reason, platform, now, zone, Lang::En)
}

/// Why an Orb waits for review, localized for `lang`.
pub fn pause_reason_in(
    reason: &PauseReason,
    platform: Platform,
    now: Timestamp,
    zone: &TimeZone,
    lang: Lang,
) -> String {
    match reason {
        PauseReason::ChangedBy(name) => match lang {
            Lang::En => format!("{name} changed what it can do."),
            Lang::Fr => format!("{name} a modifié ses autorisations."),
            Lang::Es => format!("{name} cambió sus permisos."),
        },
        PauseReason::ChangedByItself => lang
            .pick(
                "It changed what it can do.",
                "Ses autorisations ont changé.",
                "Cambió sus permisos.",
            )
            .to_owned(),
        PauseReason::ChangedBySomeone => lang
            .pick(
                "Someone changed what it can do.",
                "Quelqu'un a modifié ses autorisations.",
                "Alguien cambió sus permisos.",
            )
            .to_owned(),
        PauseReason::Ended(until) => {
            let formatted = day(*until, now, zone, lang);
            match lang {
                Lang::En => format!("Your approval ended on {formatted}."),
                Lang::Fr => format!("Votre approbation a expiré le {formatted}."),
                Lang::Es => format!("Tu aprobación venció el {formatted}."),
            }
        }
        PauseReason::NotHere => {
            let device = this_device_in_a_sentence_in(platform, lang);
            match lang {
                Lang::En => format!("It isn't set to run on {device}."),
                Lang::Fr => format!("Il n'est pas configuré pour tourner sur {device}."),
                Lang::Es => format!("No está configurado para ejecutarse en {device}."),
            }
        }
        PauseReason::NotApproved => lang
            .pick(
                "Not approved yet.",
                "Pas encore approuvé.",
                "Aún no aprobado.",
            )
            .to_owned(),
        PauseReason::Other(pause) => pause.reason_in(lang).to_owned(),
    }
}

/// How long a run took, in a short form: `42 s`, `14 min`, or `1 h 5 min`.
pub fn duration(seconds: u64) -> String {
    if seconds < 60 {
        return format!("{seconds} s");
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes} min");
    }
    let hours = minutes / 60;
    let rest = minutes % 60;
    if rest == 0 {
        format!("{hours} h")
    } else {
        format!("{hours} h {rest} min")
    }
}

/// What the footer under a finished answer says beside Copy, each part
/// left out when unknown: the model that wrote it, how long its run
/// worked, and when it finished, as `Claude Opus 5.6 · 42 s · 2:05 PM` in
/// the locale `tag`.
pub fn answer_details(
    model: Option<&str>,
    worked: Option<&str>,
    finished: Option<Timestamp>,
    (now, zone): (Timestamp, &TimeZone),
    tag: &str,
) -> String {
    let finished = finished.map(|at| finished_at(at, now, zone, tag));
    [model, worked, finished.as_deref()]
        .into_iter()
        .flatten()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// When something finished, as the locale `tag` writes it: its time if
/// today, as `2:05 PM`, else its date and time, as `Dec 21, 2:05 PM`.
pub fn finished_at(at: Timestamp, now: Timestamp, zone: &TimeZone, tag: &str) -> String {
    let lang = Lang::from_tag(tag);
    let local = at.to_zoned(zone.clone());
    let date = local.date();
    let today = now.to_zoned(zone.clone()).date();
    let time = crate::i18n::time_in(tag, local.hour(), local.minute());
    if date == today {
        return time;
    }
    let day = if date.year() == today.year() {
        lang.format_short_date(date.month(), date.day())
    } else {
        lang.format_short_date_year(date.year(), date.month(), date.day())
    };
    format!("{day}, {time}")
}

/// The line that says what started a run, as people read it in the locale
/// `tag`. The message that starts a scheduled run tells the model when in
/// digits, as `Weekdays at 3:00 · 2026-12-26 03:00`, which reads
/// `Weekdays at 3:00 · Today at 3:00 AM`.
pub fn start_line(line: &str, now: Timestamp, zone: &TimeZone, tag: &str) -> String {
    let when = line.rsplit_once(" \u{b7} ").and_then(|(what, at)| {
        let at = jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M", at).ok()?;
        Some((what, at))
    });
    let Some((what, at)) = when else {
        return line.to_owned();
    };
    let today = now.to_zoned(zone.clone()).date();
    format!("{what} \u{b7} {}", day_and_time(at, today, tag))
}

/// The day and time `at` names, as `Today at 3:00 AM` or `Dec 21 at
/// 3:00 AM` in the locale `tag`.
pub(crate) fn day_and_time(
    at: jiff::civil::DateTime,
    today: jiff::civil::Date,
    tag: &str,
) -> String {
    let lang = Lang::from_tag(tag);
    let day = match (today - at.date()).get_days() {
        0 => lang.pick("Today", "Aujourd'hui", "Hoy").to_owned(),
        1 => lang.pick("Yesterday", "Hier", "Ayer").to_owned(),
        _ if at.year() == today.year() => lang.format_short_date(at.month(), at.day()),
        _ => lang.format_short_date_year(at.year(), at.month(), at.day()),
    };
    let time = crate::i18n::time_in(tag, at.hour(), at.minute());
    let joined = match lang {
        Lang::En => "at",
        Lang::Fr => "à",
        // One o'clock is singular.
        Lang::Es if time.trim_start_matches('0').starts_with("1:") => "a la",
        Lang::Es => "a las",
    };
    format!("{day} {joined} {time}")
}

/// The day `at` falls on relative to `now`, in `zone`, as Schedule rows
/// show it (English default).
pub fn day_label(at: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    day_label_in(at, now, zone, Lang::En)
}

/// The day `at` falls on relative to `now`, localized for `lang`.
pub fn day_label_in(at: Timestamp, now: Timestamp, zone: &TimeZone, lang: Lang) -> String {
    let date = at.to_zoned(zone.clone()).date();
    let today = now.to_zoned(zone.clone()).date();
    let days = date
        .since(today)
        .map(|span| i64::from(span.get_days()))
        .unwrap_or(i64::MAX);
    match days {
        0 => lang.pick("Today", "Aujourd'hui", "Hoy").to_owned(),
        1 => lang.pick("Tomorrow", "Demain", "Mañana").to_owned(),
        2..=6 => {
            let index = usize::try_from(date.weekday().to_monday_zero_offset()).unwrap_or(0);
            crate::i18n::capitalize(lang.weekday_name(index))
        }
        _ => day(at, now, zone, lang),
    }
}

/// A folder or an object a capability names, as a line names it: its
/// last part without `.md` or a trailing slash, as `Finance` for
/// `Work/Finance/`.
fn place_name(target: &str) -> &str {
    let target = target.trim_end_matches('/');
    let last = target.rsplit('/').next().unwrap_or(target);
    last.strip_suffix(".md").unwrap_or(last)
}

/// What `capabilities` allow, one line each, in the order ADR 0009 lists
/// the fields, as the review sheet words them. `provider` names each
/// provider, and `plugin_name` each plugin.
pub fn capability_lines(
    capabilities: &Capabilities,
    provider: &dyn Fn(&str) -> String,
    plugin_name: &dyn Fn(&str) -> String,
    lang: Lang,
) -> Vec<String> {
    let mut lines = Vec::new();
    for tool in &capabilities.tools {
        if tool == EVERYTHING {
            lines.push(
                lang.pick(
                    "Use Noura's tools",
                    "Utiliser les outils de Noura",
                    "Usar las herramientas de Noura",
                )
                .to_owned(),
            );
        } else if let Some((plugin, name)) = tool.split_once("__") {
            let plugin = plugin_name(plugin);
            lines.push(if name == "*" {
                crate::format_in!(lang, "Use {plugin}", "Utiliser {plugin}", "Usar {plugin}")
            } else {
                crate::format_in!(
                    lang,
                    "Use {plugin}: {name}",
                    "Utiliser {plugin} : {name}",
                    "Usar {plugin}: {name}"
                )
            });
        } else {
            lines.push(crate::format_in!(
                lang,
                "Use {tool}",
                "Utiliser {tool}",
                "Usar {tool}"
            ));
        }
    }
    if capabilities.reads.is_empty() {
        lines.push(
            lang.pick(
                "Read the whole workspace",
                "Lire tout l'espace de travail",
                "Leer todo el espacio de trabajo",
            )
            .to_owned(),
        );
    }
    for read in &capabilities.reads {
        lines.push(crate::format_in!(
            lang,
            "Read {}",
            "Lire {}",
            "Leer {}",
            place_name(read)
        ));
    }
    for write in &capabilities.writes {
        lines.push(if write == EVERYTHING {
            lang.pick(
                "Change files in the whole workspace",
                "Modifier les fichiers de tout l'espace de travail",
                "Cambiar archivos en todo el espacio de trabajo",
            )
            .to_owned()
        } else {
            crate::format_in!(
                lang,
                "Change files in {}",
                "Modifier les fichiers dans {}",
                "Cambiar archivos en {}",
                place_name(write)
            )
        });
    }
    for trigger in &capabilities.triggers {
        let words = trigger_words_in(trigger, lang);
        lines.push(if trigger.trim_start().starts_with("schedule ") {
            crate::format_in!(
                lang,
                "Run on a schedule: {words}",
                "Exécuter selon un horaire : {words}",
                "Ejecutar según un horario: {words}"
            )
        } else {
            // `When a meeting ends` reads `Run when a meeting ends`.
            let mut letters = words.chars();
            let words: String = letters
                .next()
                .map(|first| first.to_lowercase().chain(letters).collect())
                .unwrap_or_default();
            crate::format_in!(lang, "Run {words}", "Exécuter {words}", "Ejecutar {words}")
        });
    }
    for host in &capabilities.network {
        lines.push(crate::format_in!(
            lang,
            "Reach {host}",
            "Joindre {host}",
            "Conectarse con {host}"
        ));
    }
    for connector in &capabilities.connectors {
        lines.push(crate::format_in!(
            lang,
            "Use {connector}",
            "Utiliser {connector}",
            "Usar {connector}"
        ));
    }
    if capabilities.code {
        lines.push(
            lang.pick("Run code", "Exécuter du code", "Ejecutar código")
                .to_owned(),
        );
    }
    if capabilities.browser {
        lines.push(
            lang.pick(
                "Use a browser",
                "Utiliser un navigateur",
                "Usar un navegador",
            )
            .to_owned(),
        );
    }
    if capabilities.full_access {
        lines.push(
            lang.pick("Full access", "Accès complet", "Acceso total")
                .to_owned(),
        );
    }
    if capabilities.approval == ApprovalMode::Auto {
        lines.push(
            lang.pick(
                "Stop asking before changes",
                "Ne plus demander avant de modifier",
                "Dejar de preguntar antes de cambiar",
            )
            .to_owned(),
        );
    }
    if let Some(id) = &capabilities.provider {
        lines.push(crate::format_in!(
            lang,
            "Use {}",
            "Utiliser {}",
            "Usar {}",
            provider(id)
        ));
    }
    lines
}

/// How a run stands or ended, in a word or two (English default).
pub fn run_status(status: RunStatus, quiet: bool) -> &'static str {
    run_status_in(status, quiet, Lang::En)
}

/// How a run stands or ended, localized for `lang`.
pub fn run_status_in(status: RunStatus, quiet: bool, lang: Lang) -> &'static str {
    match status {
        RunStatus::Queued => lang.pick(
            "Queued for your computer",
            "En file pour votre ordinateur",
            "En cola para tu equipo",
        ),
        RunStatus::Running => lang.pick("Running", "En cours", "En ejecución"),
        RunStatus::Waiting => lang.pick("Waiting for you", "En attente", "Esperando tu respuesta"),
        RunStatus::Succeeded if quiet => {
            lang.pick("Nothing new", "Rien de nouveau", "Sin novedades")
        }
        RunStatus::Succeeded => lang.pick("Done", "Terminé", "Listo"),
        RunStatus::Interrupted | RunStatus::Cancelled => lang.pick("Stopped", "Arrêté", "Detenido"),
        RunStatus::Failed => lang.pick("Failed", "Échec", "Error"),
    }
}

/// How Home says a run ended once Undo run took it back, localized for `lang`.
pub fn undone_in(lang: Lang) -> &'static str {
    lang.pick("Undone", "Modifications défaites", "Deshecho")
}

/// A plugin tool's names for the step table: its plugin's display name,
/// its tool name and the words its manifest gives, when any.
#[derive(Debug, Clone, Copy)]
pub struct PluginWords<'a> {
    pub plugin_name: &'a str,
    pub tool: &'a str,
    pub words: Option<&'a plugin_host::ToolWord>,
}

/// The icon a run step shows for `tool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepIcon {
    Web,
    Read,
    Write,
    Edit,
    Ask,
    Command,
    Browser,
    Notes,
    Memory,
    Plugin,
}

/// The icon of the step for `tool`.
pub fn step_icon(tool: &str) -> StepIcon {
    match tool {
        "web_search" | "web_fetch" => StepIcon::Web,
        "read" => StepIcon::Read,
        "write" => StepIcon::Write,
        "edit" | "propose_change" => StepIcon::Edit,
        "ask" | "suggest_routine" => StepIcon::Ask,
        "bash" => StepIcon::Command,
        "search" | "list" => StepIcon::Notes,
        name if name.starts_with("browser_") => StepIcon::Browser,
        _ => StepIcon::Plugin,
    }
}

/// Fill the `{field}` placeholders of a manifest's words from the call's
/// JSON `arguments`, such as `Send an email to {to}`. None when the
/// arguments aren't an object holding every field as text.
pub fn fill(template: &str, arguments: &str) -> Option<String> {
    if !template.contains('{') && !template.contains('}') {
        return Some(template.to_owned());
    }
    let arguments: Value = serde_json::from_str(arguments).ok()?;
    let object = arguments.as_object()?;
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        filled.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('}')?;
        let name = &after[..end];
        let value = object.get(name)?.as_str()?;
        filled.push_str(&one_line(value));
        rest = &after[end + 1..];
    }
    if rest.contains('}') {
        return None;
    }
    filled.push_str(rest);
    Some(filled)
}

/// What a run does while a call to `tool` with `arguments`, JSON text,
/// runs: `Searching the web`, `Reading twilio.com/pricing`. None for a
/// call that shows no step, as `noura__plan`'s, whose plan shows itself.
pub fn doing(tool: &str, arguments: &str) -> Option<String> {
    doing_with(tool, arguments, None)
}

/// What a tool call asks to do while it waits for your approval, or once
/// you denied it: a plugin tool's manifest `ask` words, or `Use Plugin:
/// tool`, and for Noura's own tools the words its approval names them by.
pub fn ask_with(tool: &str, arguments: &str, plugin: Option<&PluginWords>) -> String {
    ask_in(tool, arguments, plugin, Lang::En)
}

/// [`ask_with`], localized for `lang`.
pub fn ask_in(tool: &str, arguments: &str, plugin: Option<&PluginWords>, lang: Lang) -> String {
    let used = |name: &str| match lang {
        Lang::En => format!("Use {name}"),
        Lang::Fr => format!("Utiliser {name}"),
        Lang::Es => format!("Usar {name}"),
    };
    if let Some(plugin) = plugin {
        if let Some(words) = plugin.words
            && let Some(ask) = words
                .ask
                .as_ref()
                .and_then(|template| fill(template, arguments))
        {
            return ask;
        }
        return used(&format!("{}: {}", plugin.plugin_name, spaced(plugin.tool)));
    }
    match tool {
        "write" | "edit" | "propose_change" => doing_in(tool, arguments, None, lang),
        "install_plugin" => Some(
            lang.pick(
                "Install a plugin",
                "Installer une extension",
                "Instalar un complemento",
            )
            .to_owned(),
        ),
        "suggest_routine" => Some(
            lang.pick("Add a routine", "Ajouter une routine", "Añadir una rutina")
                .to_owned(),
        ),
        "read" => done_in(tool, "{}", None, None, lang),
        "web_fetch" if lang == Lang::En => {
            let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
            Some(match arguments["url"].as_str().map(one_line) {
                Some(url) => format!("Read {url}"),
                None => "Read a page".to_owned(),
            })
        }
        "search" | "list" | "web_search" | "web_fetch" => {
            done_in(tool, arguments, None, None, lang)
        }
        name if name.starts_with("browser_") => {
            browser_words_in(name, arguments, None, false, lang)
        }
        _ => None,
    }
    .unwrap_or_else(|| used(&plugin_tool(tool)))
}

/// [`doing`], with a plugin tool's manifest words when it has them.
pub fn doing_with(tool: &str, arguments: &str, plugin: Option<&PluginWords>) -> Option<String> {
    doing_in(tool, arguments, plugin, Lang::En)
}

/// A parsed `noura-mcp` command executed through `bash`, for human-friendly
/// step wording in conversations (raw commands remain visible in Run details).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum McpCommand {
    Servers,
    Search,
    Describe { server: String, tool: String },
    Call { server: String, tool: String },
}

/// Parse a standalone `noura-mcp` invocation from a `bash` command line.
/// Compound commands (`&&`, `;`, `|`, redirects, newlines) return `None` so
/// multi-step scripts still read as shell commands.
pub(crate) fn mcp_command(command: &str) -> Option<McpCommand> {
    let trimmed = command.trim();
    if !trimmed.starts_with("noura-mcp") || trimmed.contains(['\n', '\r']) {
        return None;
    }
    let words = simple_words(trimmed)?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["noura-mcp", "servers"] => Some(McpCommand::Servers),
        ["noura-mcp", "search", ..] => Some(McpCommand::Search),
        ["noura-mcp", "describe", server, tool] if !server.is_empty() && !tool.is_empty() => {
            Some(McpCommand::Describe {
                server: (*server).to_owned(),
                tool: (*tool).to_owned(),
            })
        }
        ["noura-mcp", "call", server, tool, ..] if !server.is_empty() && !tool.is_empty() => {
            Some(McpCommand::Call {
                server: (*server).to_owned(),
                tool: (*tool).to_owned(),
            })
        }
        _ => None,
    }
}

/// Tokenize a single shell command without pipes, chaining, redirects or
/// command substitution.
fn simple_words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut current: Option<String> = None;
    let mut chars = command.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\'' | '"' => {
                let buf = current.get_or_insert_default();
                loop {
                    match chars.next()? {
                        end if end == ch => break,
                        '\\' if ch == '"' => {
                            buf.push(chars.next()?);
                        }
                        '$' | '`' if ch == '"' => return None,
                        other => buf.push(other),
                    }
                }
            }
            '\\' => {
                let escaped = chars.next()?;
                current.get_or_insert_default().push(escaped);
            }
            ' ' | '\t' => {
                if let Some(word) = current.take() {
                    words.push(word);
                }
            }
            ';' | '|' | '&' | '>' | '<' | '`' | '$' | '(' | ')' => return None,
            other => current.get_or_insert_default().push(other),
        }
    }
    if let Some(word) = current {
        words.push(word);
    }
    Some(words)
}

/// Human-friendly display name for an MCP server ID (`google-calendar` -> `Google calendar`).
pub(crate) fn server_display(server: &str) -> String {
    let spaced = spaced(server);
    let mut chars = spaced.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn mcp_doing(cmd: &McpCommand, lang: Lang) -> String {
    match cmd {
        McpCommand::Servers => lang
            .pick(
                "Checking connected tools",
                "Vérification des outils connectés",
                "Comprobando herramientas conectadas",
            )
            .to_owned(),
        McpCommand::Search => lang
            .pick(
                "Searching connected tools",
                "Recherche d'outils connectés",
                "Buscando herramientas conectadas",
            )
            .to_owned(),
        McpCommand::Describe { server, tool } => {
            let server = server_display(server);
            let tool = spaced(tool);
            match lang {
                Lang::En => format!("Checking {server}: {tool}"),
                Lang::Fr => format!("Vérification de {server} : {tool}"),
                Lang::Es => format!("Comprobando {server}: {tool}"),
            }
        }
        McpCommand::Call { server, .. } => {
            let server = server_display(server);
            match lang {
                Lang::En => format!("Running {server}\u{2026}"),
                Lang::Fr => format!("Exécution de {server}\u{2026}"),
                Lang::Es => format!("Ejecutando {server}\u{2026}"),
            }
        }
    }
}

fn mcp_done(cmd: &McpCommand, lang: Lang) -> String {
    match cmd {
        McpCommand::Servers => lang
            .pick(
                "Checked connected tools",
                "Outils connectés vérifiés",
                "Herramientas conectadas comprobadas",
            )
            .to_owned(),
        McpCommand::Search => lang
            .pick(
                "Searched connected tools",
                "Recherche d'outils connectés effectuée",
                "Búsqueda de herramientas conectadas realizada",
            )
            .to_owned(),
        McpCommand::Describe { server, tool } => {
            let server = server_display(server);
            let tool = spaced(tool);
            match lang {
                Lang::En => format!("Checked {server}: {tool}"),
                Lang::Fr => format!("Vérifié : {server} : {tool}"),
                Lang::Es => format!("Comprobado: {server}: {tool}"),
            }
        }
        McpCommand::Call { server, tool } => {
            let server = server_display(server);
            let tool = spaced(tool);
            match lang {
                Lang::En => format!("Used {server}: {tool}"),
                Lang::Fr => format!("Utilisé : {server} : {tool}"),
                Lang::Es => format!("Usado: {server}: {tool}"),
            }
        }
    }
}

/// [`doing_with`], localized for `lang`.
pub fn doing_in(
    tool: &str,
    arguments: &str,
    plugin: Option<&PluginWords>,
    lang: Lang,
) -> Option<String> {
    // Following a command keeps the step its command showed.
    if tool == "bash_poll" {
        return None;
    }
    if tool.starts_with("browser_") {
        return browser_words_in(tool, arguments, None, false, lang);
    }
    if let Some(plugin) = plugin
        && let Some(words) = plugin.words
        && let Some(doing) = words
            .doing
            .as_ref()
            .and_then(|template| fill(template, arguments))
    {
        return Some(doing);
    }
    let using = |name: &str| match lang {
        Lang::En => format!("Using {name}"),
        Lang::Fr => format!("Utilisation de {name}"),
        Lang::Es => format!("Usando {name}"),
    };
    if let Some(plugin) = plugin {
        return Some(using(&format!(
            "{}: {}",
            plugin.plugin_name,
            spaced(plugin.tool)
        )));
    }
    let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
    let field = |name: &str| arguments[name].as_str().map(one_line);
    // The words before what a call works on, or the words for a call that
    // names nothing.
    let on = |named: Option<String>, with: [&str; 3], without: [&str; 3]| match named {
        Some(named) => format!("{}{named}", lang.pick(with[0], with[1], with[2])),
        None => lang.pick(without[0], without[1], without[2]).to_owned(),
    };
    Some(match tool {
        "web_search" => lang
            .pick(
                "Searching the web",
                "Recherche sur le web",
                "Buscando en la web",
            )
            .to_owned(),
        "web_fetch" => on(
            field("url").map(|url| page(&url)),
            ["Reading ", "Lecture de ", "Leyendo "],
            ["Reading a page", "Lecture d'une page", "Leyendo una página"],
        ),
        "read" => on(
            field("path"),
            ["Reading ", "Lecture de ", "Leyendo "],
            ["Reading a note", "Lecture d'une note", "Leyendo una nota"],
        ),
        "write" => on(
            field("path"),
            ["Writing ", "Écriture de ", "Escribiendo "],
            [
                "Writing a file",
                "Écriture d'un fichier",
                "Escribiendo un archivo",
            ],
        ),
        "edit" => on(
            field("path"),
            ["Editing ", "Modification de ", "Editando "],
            [
                "Editing a file",
                "Modification d'un fichier",
                "Editando un archivo",
            ],
        ),
        "propose_change" => on(
            field("path"),
            [
                "Proposing changes to ",
                "Proposition de modifications pour ",
                "Proponiendo cambios en ",
            ],
            [
                "Proposing a change",
                "Proposition d'une modification",
                "Proponiendo un cambio",
            ],
        ),
        "install_plugin" => lang
            .pick(
                "Installing a plugin",
                "Installation d'une extension",
                "Instalando un complemento",
            )
            .to_owned(),
        "search" => lang
            .pick(
                "Searching notes",
                "Recherche dans les notes",
                "Buscando en las notas",
            )
            .to_owned(),
        "list" => lang
            .pick(
                "Listing notes",
                "Parcours des notes",
                "Recorriendo las notas",
            )
            .to_owned(),
        "suggest_routine" => lang
            .pick(
                "Suggesting a routine",
                "Suggestion d'une routine",
                "Sugiriendo una rutina",
            )
            .to_owned(),
        "ask" => lang
            .pick(
                "Waiting for you",
                "En attente de votre réponse",
                "Esperando tu respuesta",
            )
            .to_owned(),
        "mcp_search" => mcp_doing(&McpCommand::Search, lang),
        "mcp_call" => match (arguments["server"].as_str(), arguments["tool"].as_str()) {
            (Some(server), Some(tool)) if !server.is_empty() && !tool.is_empty() => mcp_doing(
                &McpCommand::Call {
                    server: server.to_owned(),
                    tool: tool.to_owned(),
                },
                lang,
            ),
            _ => lang
                .pick(
                    "Using a connected tool",
                    "Utilisation d'un outil connecté",
                    "Usando una herramienta conectada",
                )
                .to_owned(),
        },
        "bash" => {
            if let Some(cmd) = arguments["command"].as_str().and_then(mcp_command) {
                mcp_doing(&cmd, lang)
            } else {
                on(
                    field("command").map(|command| format!("`{command}`")),
                    ["Running ", "Exécution de ", "Ejecutando "],
                    [
                        "Running a command",
                        "Exécution d'une commande",
                        "Ejecutando un comando",
                    ],
                )
            }
        }
        _ => using(&plugin_tool(tool)),
    })
}

/// What a run did once a call to `tool` with `arguments` ended, from its
/// `result` JSON text when it has one: `Searched the web for "query"`,
/// `Opened twilio.com/pricing`. None for a call that shows no step.
pub fn done(tool: &str, arguments: &str) -> Option<String> {
    done_with(tool, arguments, None, None)
}

/// [`done`], with the call's result and a plugin tool's manifest words.
pub fn done_with(
    tool: &str,
    arguments: &str,
    result: Option<&str>,
    plugin: Option<&PluginWords>,
) -> Option<String> {
    done_in(tool, arguments, result, plugin, Lang::En)
}

/// [`done_with`], localized for `lang`.
pub fn done_in(
    tool: &str,
    arguments: &str,
    result: Option<&str>,
    plugin: Option<&PluginWords>,
    lang: Lang,
) -> Option<String> {
    if tool == "bash_poll" {
        return None;
    }
    if tool.starts_with("browser_") {
        return browser_words_in(tool, arguments, None, true, lang);
    }
    if let Some(plugin) = plugin
        && let Some(words) = plugin.words
        && let Some(done) = words
            .done
            .as_ref()
            .and_then(|template| fill(template, arguments))
    {
        return Some(done);
    }
    let used = |name: &str| match lang {
        Lang::En => format!("Used {name}"),
        Lang::Fr => format!("Utilisé : {name}"),
        Lang::Es => format!("Usado: {name}"),
    };
    if let Some(plugin) = plugin {
        return Some(used(&format!(
            "{}: {}",
            plugin.plugin_name,
            spaced(plugin.tool)
        )));
    }
    let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
    let field = |name: &str| arguments[name].as_str().map(one_line);
    let on = |named: Option<String>, with: [&str; 3], without: [&str; 3]| match named {
        Some(named) => format!("{}{named}", lang.pick(with[0], with[1], with[2])),
        None => lang.pick(without[0], without[1], without[2]).to_owned(),
    };
    Some(match tool {
        "web_search" => match (field("query"), lang) {
            (Some(query), Lang::En) => {
                format!("Searched the web for \u{201c}{query}\u{201d}")
            }
            (Some(query), Lang::Fr) => {
                format!("Recherche web : «\u{a0}{query}\u{a0}»")
            }
            (Some(query), Lang::Es) => format!("Búsqueda web: «{query}»"),
            (None, lang) => lang
                .pick(
                    "Searched the web",
                    "Recherche web effectuée",
                    "Búsqueda web realizada",
                )
                .to_owned(),
        },
        "web_fetch" => on(
            field("url").map(|url| page(&url)),
            ["Opened ", "Page consultée : ", "Página abierta: "],
            ["Opened a page", "Page consultée", "Página abierta"],
        ),
        "read" => on(
            field("path"),
            ["Read ", "Lu : ", "Leído: "],
            ["Read a note", "Note lue", "Nota leída"],
        ),
        "write" => on(
            field("path"),
            match write_verb(result) {
                Some("Created") => ["Created ", "Créé : ", "Creado: "],
                Some("Replaced") => ["Replaced ", "Remplacé : ", "Reemplazado: "],
                _ => ["Wrote ", "Écrit : ", "Escrito: "],
            },
            ["Wrote a file", "Fichier écrit", "Archivo escrito"],
        ),
        "edit" => on(
            field("path"),
            ["Edited ", "Modifié : ", "Editado: "],
            ["Edited a file", "Fichier modifié", "Archivo editado"],
        ),
        "propose_change" => on(
            field("path"),
            [
                "Proposed changes to ",
                "Modifications proposées pour ",
                "Cambios propuestos para ",
            ],
            [
                "Proposed a change",
                "Modification proposée",
                "Cambio propuesto",
            ],
        ),
        "install_plugin" => {
            let result: Value =
                serde_json::from_str(result.unwrap_or_default()).unwrap_or_default();
            let named = result["name"].as_str().map(one_line);
            match result["status"].as_str() {
                Some("unchanged") => {
                    let name = named.unwrap_or_default();
                    crate::format_in!(
                        lang,
                        "{name} was up to date",
                        "{name} était à jour",
                        "{name} ya estaba al día"
                    )
                }
                Some("updated") => on(
                    named,
                    ["Updated ", "Mis à jour : ", "Actualizado: "],
                    [
                        "Updated a plugin",
                        "Extension mise à jour",
                        "Complemento actualizado",
                    ],
                ),
                _ => on(
                    named,
                    ["Added ", "Ajouté : ", "Agregado: "],
                    [
                        "Added a plugin",
                        "Extension ajoutée",
                        "Complemento agregado",
                    ],
                ),
            }
        }
        "search" => lang
            .pick(
                "Searched notes",
                "Recherche effectuée dans les notes",
                "Búsqueda realizada en las notas",
            )
            .to_owned(),
        "list" => lang
            .pick("Listed notes", "Notes parcourues", "Notas recorridas")
            .to_owned(),
        "suggest_routine" => lang
            .pick("Suggested a routine", "Routine suggérée", "Rutina sugerida")
            .to_owned(),
        "ask" => lang
            .pick("Asked you", "Question posée", "Pregunta enviada")
            .to_owned(),
        "mcp_search" => mcp_done(&McpCommand::Search, lang),
        "mcp_call" => match (arguments["server"].as_str(), arguments["tool"].as_str()) {
            (Some(server), Some(tool)) if !server.is_empty() && !tool.is_empty() => mcp_done(
                &McpCommand::Call {
                    server: server.to_owned(),
                    tool: tool.to_owned(),
                },
                lang,
            ),
            _ => lang
                .pick(
                    "Used a connected tool",
                    "Outil connecté utilisé",
                    "Herramienta conectada usada",
                )
                .to_owned(),
        },
        "bash" => {
            if let Some(cmd) = arguments["command"].as_str().and_then(mcp_command) {
                mcp_done(&cmd, lang)
            } else {
                on(
                    field("command").map(|command| format!("`{command}`")),
                    ["Ran ", "Exécuté : ", "Ejecutado: "],
                    ["Ran a command", "Commande exécutée", "Comando ejecutado"],
                )
            }
        }
        _ => used(&plugin_tool(tool)),
    })
}

/// What a `noura__write` call did, as its result JSON says: `Created`
/// when it made the file, `Replaced` when it overwrote one, and `Wrote`
/// when the call didn't return a revision.
fn write_verb(result: Option<&str>) -> Option<&'static str> {
    let result: Value = serde_json::from_str(result?).ok()?;
    if result.get("revision").and_then(Value::as_str).is_none() {
        return Some("Wrote");
    }
    if result.get("created").and_then(Value::as_bool) == Some(true) {
        Some("Created")
    } else {
        Some("Replaced")
    }
}

/// What a run does while a call to the browser tool `tool` with
/// `arguments` runs, naming the element by `element`, its name as the
/// snapshot showed it: `Clicking "Subscribe"`, `Typing in "Email"`. Never
/// the text typed. None for a tool that isn't the browser's.
#[cfg_attr(not(test), allow(dead_code))]
pub fn browser_doing(tool: &str, arguments: &str, element: Option<&str>) -> Option<String> {
    browser_doing_in(tool, arguments, element, Lang::En)
}

/// [`browser_doing`], localized for `lang`.
pub fn browser_doing_in(
    tool: &str,
    arguments: &str,
    element: Option<&str>,
    lang: Lang,
) -> Option<String> {
    browser_words_in(tool, arguments, element, false, lang)
}

/// What a run did once a call to the browser tool `tool` ended:
/// `Clicked "Subscribe"`, `Typed in "Email"`, `Opened twilio.com/pricing`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn browser_done(tool: &str, arguments: &str, element: Option<&str>) -> Option<String> {
    browser_done_in(tool, arguments, element, Lang::En)
}

/// [`browser_done`], localized for `lang`.
pub fn browser_done_in(
    tool: &str,
    arguments: &str,
    element: Option<&str>,
    lang: Lang,
) -> Option<String> {
    browser_words_in(tool, arguments, element, true, lang)
}

fn browser_words_in(
    tool: &str,
    arguments: &str,
    element: Option<&str>,
    done: bool,
    lang: Lang,
) -> Option<String> {
    let tool = tool.strip_prefix("browser_")?;
    let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
    let field = |name: &str| arguments[name].as_str().map(one_line);
    let quoted = |text: &str| {
        let text = one_line(text);
        match lang {
            Lang::En => format!("\u{201c}{text}\u{201d}"),
            Lang::Fr => format!("«\u{a0}{text}\u{a0}»"),
            Lang::Es => format!("«{text}»"),
        }
    };
    let named = element.map(quoted);
    let on = |named: Option<String>, with: [&str; 3], without: [&str; 3]| match named {
        Some(named) => format!("{}{named}", lang.pick(with[0], with[1], with[2])),
        None => lang.pick(without[0], without[1], without[2]).to_owned(),
    };
    let (doing, did) = match tool {
        "open" => {
            let url = field("url").map(|url| page(&url));
            (
                on(
                    url.clone(),
                    ["Reading ", "Lecture de ", "Leyendo "],
                    ["Reading a page", "Lecture d'une page", "Leyendo una página"],
                ),
                on(
                    url,
                    ["Opened ", "Page consultée : ", "Página abierta: "],
                    ["Opened a page", "Page consultée", "Página abierta"],
                ),
            )
        }
        "snapshot" => (
            lang.pick(
                "Reading the page",
                "Lecture de la page",
                "Leyendo la página",
            )
            .to_owned(),
            lang.pick("Read the page", "Page lue", "Página leída")
                .to_owned(),
        ),
        "click" => (
            on(
                named.clone(),
                ["Clicking ", "Clic sur ", "Haciendo clic en "],
                [
                    "Clicking on the page",
                    "Clic sur la page",
                    "Haciendo clic en la página",
                ],
            ),
            on(
                named,
                ["Clicked ", "Cliqué sur ", "Clic en "],
                [
                    "Clicked on the page",
                    "Cliqué sur la page",
                    "Clic en la página",
                ],
            ),
        ),
        "type" => (
            on(
                named.clone(),
                ["Typing in ", "Saisie dans ", "Escribiendo en "],
                [
                    "Typing in a field",
                    "Saisie dans un champ",
                    "Escribiendo en un campo",
                ],
            ),
            on(
                named,
                ["Typed in ", "Saisi dans ", "Escrito en "],
                [
                    "Typed in a field",
                    "Saisi dans un champ",
                    "Escrito en un campo",
                ],
            ),
        ),
        "select" => {
            let option = field("value").map(|value| quoted(&value));
            (
                on(
                    option.clone(),
                    ["Picking ", "Sélection de ", "Eligiendo "],
                    [
                        "Picking an option",
                        "Sélection d'une option",
                        "Eligiendo una opción",
                    ],
                ),
                on(
                    option,
                    ["Picked ", "Sélectionné : ", "Elegido: "],
                    ["Picked an option", "Option sélectionnée", "Opción elegida"],
                ),
            )
        }
        "press" => {
            let key = field("key");
            (
                on(
                    key.clone(),
                    ["Pressing ", "Appui sur ", "Pulsando "],
                    [
                        "Pressing a key",
                        "Appui sur une touche",
                        "Pulsando una tecla",
                    ],
                ),
                on(
                    key,
                    ["Pressed ", "Appuyé sur ", "Pulsado: "],
                    ["Pressed a key", "Touche appuyée", "Tecla pulsada"],
                ),
            )
        }
        "scroll" => (
            lang.pick("Scrolling", "Défilement", "Desplazando")
                .to_owned(),
            lang.pick("Scrolled", "Défilé", "Desplazado").to_owned(),
        ),
        "back" => (
            lang.pick("Going back", "Retour en arrière", "Volviendo atrás")
                .to_owned(),
            lang.pick("Went back", "Revenu en arrière", "Vuelto atrás")
                .to_owned(),
        ),
        "tabs" => (
            lang.pick(
                "Looking at tabs",
                "Consultation des onglets",
                "Revisando pestañas",
            )
            .to_owned(),
            lang.pick("Looked at tabs", "Onglets consultés", "Pestañas revisadas")
                .to_owned(),
        ),
        "screenshot" => (
            lang.pick(
                "Taking a screenshot",
                "Capture d'écran en cours",
                "Tomando una captura",
            )
            .to_owned(),
            lang.pick(
                "Took a screenshot",
                "Capture d'écran prise",
                "Captura tomada",
            )
            .to_owned(),
        ),
        "upload" => {
            let file = field("path").and_then(|path| {
                std::path::Path::new(&path)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            });
            (
                on(
                    file.clone(),
                    ["Uploading ", "Envoi de ", "Subiendo "],
                    [
                        "Uploading a file",
                        "Envoi d'un fichier",
                        "Subiendo un archivo",
                    ],
                ),
                on(
                    file,
                    ["Uploaded ", "Envoyé : ", "Subido: "],
                    ["Uploaded a file", "Fichier envoyé", "Archivo subido"],
                ),
            )
        }
        _ => return None,
    };
    Some(if done { did } else { doing })
}

/// A plugin's tool name with its separators as spaces: `add_ingredient`
/// reads as `add ingredient`.
fn spaced(tool: &str) -> String {
    tool.replace(['_', '-'], " ")
}

/// The longest a step's words run, in characters, so a long address or
/// query can't fill a row.
const STEP_CHARS: usize = 80;

/// `text` on one line, cut to fit a step.
pub(super) fn one_line(text: &str) -> String {
    let line: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    if line.chars().count() <= STEP_CHARS {
        return line;
    }
    let mut cut: String = line.chars().take(STEP_CHARS - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// How Home says a run ended once Undo run took it back.
pub const UNDONE: &str = "Undone";

/// `text` on one line, whole when `fits` takes it, or else cut after the
/// last whole word that leaves room for the ellipsis that ends it. A
/// first word too long to fit is cut inside. Every place a run's or a
/// chat's title is cut uses this, so they all cut alike.
pub fn shorten(text: &str, fits: impl Fn(&str) -> bool) -> String {
    let line: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    if fits(&line) {
        return line;
    }
    let ended = |start: &str| {
        let mut cut = start
            .trim_end_matches([',', ';', ':', '.', '-', '\u{2013}', '\u{2014}', ' '])
            .to_owned();
        cut.push('\u{2026}');
        cut
    };
    let words: Vec<&str> = line.split(' ').collect();
    let mut best = None;
    for count in 1..words.len() {
        let cut = ended(&words[..count].join(" "));
        if fits(&cut) {
            best = Some(cut);
        } else {
            break;
        }
    }
    if let Some(best) = best {
        return best;
    }
    let chars: Vec<char> = line.chars().collect();
    let mut kept = chars.len();
    while kept > 0 {
        kept -= 1;
        let cut = ended(&chars[..kept].iter().collect::<String>());
        if fits(&cut) {
            return cut;
        }
    }
    "\u{2026}".to_owned()
}

/// `text` cut by [`shorten`] to at most `chars` characters.
pub fn short_title(text: &str, chars: usize) -> String {
    shorten(text, |cut| cut.chars().count() <= chars)
}

/// A page's address without its scheme, `www.`, query or trailing slash:
/// `twilio.com/pricing`.
fn page(url: &str) -> String {
    let rest = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .trim_start_matches("www.");
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    rest.trim_end_matches('/').to_owned()
}

/// A plugin tool's name as `Plugin: tool`, such as `Tasks: create` for
/// `tasks__create`, or the name itself when it names no plugin.
fn plugin_tool(name: &str) -> String {
    match name.split_once("__") {
        Some((plugin, tool)) if !plugin.is_empty() && !tool.is_empty() => {
            let mut letters = plugin.chars();
            let plugin: String = letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect())
                .unwrap_or_default();
            format!("{plugin}: {tool}")
        }
        _ => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_cut_between_words_with_an_ellipsis() {
        let title = "Plan the vegetable garden for spring, with beds for tomatoes and beans";
        let short = short_title(title, 40);
        assert_eq!(short, "Plan the vegetable garden for spring\u{2026}");
        assert!(short.chars().count() <= 40);
        assert_eq!(short_title("Plan the garden", 40), "Plan the garden");
        // A first word too long is cut inside it.
        assert_eq!(short_title(&"a".repeat(10), 5), "aaaa\u{2026}");
        // Line breaks and tabs read as spaces.
        assert_eq!(short_title("Plan\nthe\tgarden", 40), "Plan the garden");
    }

    fn doing_(tool: &str, arguments: &str) -> String {
        doing(tool, arguments).unwrap()
    }

    fn done_(tool: &str, arguments: &str) -> String {
        done(tool, arguments).unwrap()
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    #[test]
    fn browser_steps_name_the_element_and_never_the_text() {
        let typed = r#"{"ref":"e3","text":"hunter2"}"#;
        assert_eq!(
            browser_doing("browser_type", typed, Some("Password")).unwrap(),
            "Typing in \u{201c}Password\u{201d}"
        );
        let done = browser_done("browser_type", typed, Some("Password")).unwrap();
        assert_eq!(done, "Typed in \u{201c}Password\u{201d}");
        assert!(!done.contains("hunter2"));
        assert_eq!(
            browser_done("browser_click", r#"{"ref":"e2"}"#, Some("Subscribe")).unwrap(),
            "Clicked \u{201c}Subscribe\u{201d}"
        );
        assert_eq!(
            browser_done(
                "browser_open",
                r#"{"url":"https://www.twilio.com/pricing"}"#,
                None
            )
            .unwrap(),
            "Opened twilio.com/pricing"
        );
        assert_eq!(
            browser_done_in(
                "browser_click",
                r#"{"ref":"e2"}"#,
                Some("Subscribe"),
                Lang::Fr
            )
            .unwrap(),
            "Cliqué sur «\u{a0}Subscribe\u{a0}»"
        );
        assert_eq!(
            browser_done_in(
                "browser_click",
                r#"{"ref":"e2"}"#,
                Some("Subscribe"),
                Lang::Es
            )
            .unwrap(),
            "Clic en «Subscribe»"
        );
        assert_eq!(browser_doing("read", "{}", None), None);
    }

    #[test]
    fn steps_read_from_the_tool_and_its_arguments() {
        let fetch = r#"{"url":"https://www.twilio.com/pricing/?ref=x"}"#;
        assert_eq!(doing_("web_fetch", fetch), "Reading twilio.com/pricing");
        assert_eq!(done_("web_fetch", fetch), "Opened twilio.com/pricing");
        let search = r#"{"query":"Italian\nnumbers"}"#;
        assert_eq!(doing_("web_search", search), "Searching the web");
        assert_eq!(
            done_("web_search", search),
            "Searched the web for \u{201c}Italian numbers\u{201d}"
        );
        let read = r#"{"path":"Clients/Acme.md"}"#;
        assert_eq!(doing_("read", read), "Reading Clients/Acme.md");
        assert_eq!(done_("read", read), "Read Clients/Acme.md");
        let edit = r#"{"path":"Clients/Acme.md","edits":[]}"#;
        assert_eq!(doing_("edit", edit), "Editing Clients/Acme.md");
        assert_eq!(done_("edit", edit), "Edited Clients/Acme.md");
        assert_eq!(doing("bash_poll", "{}"), None);
        assert_eq!(doing_("tasks__create", "{}"), "Using Tasks: create");
        assert_eq!(done_("tasks__create", "not json"), "Used Tasks: create");
        let mcp = r#"{"command":"noura-mcp call ticker tick '{}'"}"#;
        assert_eq!(doing_("bash", mcp), "Running Ticker\u{2026}");
        assert_eq!(done_("bash", mcp), "Used Ticker: tick");
        assert_eq!(
            done_in("bash", mcp, None, None, Lang::Fr),
            Some("Utilisé : Ticker : tick".to_owned())
        );
        assert_eq!(
            done_in("bash", mcp, None, None, Lang::Es),
            Some("Usado: Ticker: tick".to_owned())
        );
        let compound = r#"{"command":"noura-mcp call ticker tick '{}' && echo ok"}"#;
        assert!(done_("bash", compound).starts_with("Ran `noura-mcp"));
    }

    #[test]
    fn a_long_step_is_cut_to_one_short_line() {
        let long = format!(r#"{{"path":"{}"}}"#, "a/".repeat(100));
        let words = doing_("read", &long);
        assert_eq!(words.chars().count(), "Reading ".len() + STEP_CHARS);
        assert!(words.ends_with('\u{2026}'));
    }

    #[test]
    fn this_device_has_its_platforms_name() {
        assert_eq!(this_device(Platform::MacOs), "This Mac");
        assert_eq!(this_device(Platform::Windows), "This PC");
        assert_eq!(this_device(Platform::Linux), "This computer");
        assert_eq!(
            only_here(Platform::MacOs, Lang::Fr),
            "Seulement sur cet ordinateur"
        );
        assert_eq!(only_here(Platform::Ios, Lang::En), "Only on this iPhone");
        assert_eq!(only_here(Platform::Ios, Lang::Es), "Solo en este iPhone");
        let waits = "The sync server can't be reached.";
        assert_eq!(message_here(Platform::MacOs, Lang::En, waits), waits);
        assert_eq!(
            message_here(Platform::Ios, Lang::Fr, waits),
            "Impossible de joindre le serveur de synchronisation."
        );
        assert_eq!(
            message_here(Platform::Ios, Lang::En, "This computer"),
            "This iPhone"
        );
        assert_eq!(
            message_here(Platform::Ios, Lang::Es, "This computer"),
            "Este iPhone"
        );
        // A phone offers no plan to buy.
        let over = crate::folder_sync::over_plan_line(true);
        assert_eq!(message_here(Platform::MacOs, Lang::En, over), over);
        assert_eq!(
            message_here(Platform::Ios, Lang::En, over),
            "This workspace is over your plan. Your changes wait on this iPhone."
        );
        assert_eq!(
            message_here(Platform::Ios, Lang::Fr, over),
            "Cet espace de travail dépasse votre forfait. Vos modifications attendent sur cet iPhone."
        );
        assert_eq!(this_device_in(Platform::MacOs, Lang::Fr), "Ce Mac");
        assert_eq!(this_device_in(Platform::Windows, Lang::Es), "Este PC");
        assert_eq!(
            run_status_in(RunStatus::Running, false, Lang::Fr),
            "En cours"
        );
        assert_eq!(
            run_status_in(RunStatus::Waiting, false, Lang::Es),
            "Esperando tu respuesta"
        );
        assert_eq!(
            crate::grants::Pause::UnknownDevice.reason_in(Lang::En),
            "An unrecognized device approved this."
        );
        assert_eq!(
            crate::grants::Pause::UnknownDevice.reason_in(Lang::Fr),
            "Un appareil non reconnu a approuvé ceci."
        );
        assert_eq!(
            crate::grants::Pause::UnknownDevice.reason_in(Lang::Es),
            "Un dispositivo no reconocido aprobó esto."
        );
        assert_eq!(
            crate::grants::Pause::KeyUnavailable.code(),
            "grant_key_unavailable"
        );
        assert_eq!(
            crate::grants::Pause::KeyUnavailable.reason_in(Lang::En),
            "Couldn't read this device's signing key. Unlock your credential store and try again."
        );
        assert_eq!(
            crate::grants::Pause::KeyUnavailable.reason_in(Lang::Fr),
            "Impossible de lire la clé de signature de cet appareil. Déverrouillez votre trousseau et réessayez."
        );
        assert_eq!(
            crate::grants::Pause::KeyUnavailable.reason_in(Lang::Es),
            "No se pudo leer la clave de firma de este dispositivo. Desbloquea tu almacén de credenciales e inténtalo de nuevo."
        );
    }

    #[test]
    fn an_answer_says_its_model_how_long_and_when_in_each_language() {
        let zone = TimeZone::fixed(jiff::tz::offset(-5));
        let now: Timestamp = "2026-12-22T20:00:00Z".parse().unwrap();
        let today: Timestamp = "2026-12-22T19:05:00Z".parse().unwrap();
        let earlier: Timestamp = "2026-12-21T19:05:00Z".parse().unwrap();
        let last_year: Timestamp = "2025-12-21T19:05:00Z".parse().unwrap();
        let details = |model, worked, finished, tag| {
            answer_details(model, worked, finished, (now, &zone), tag)
        };
        let opus = Some("Claude Opus 5.6");
        assert_eq!(
            details(opus, Some("42 s"), Some(today), "en-US"),
            "Claude Opus 5.6 \u{b7} 42 s \u{b7} 2:05 PM"
        );
        for (tag, day, year) in [
            ("en-GB", "Dec 21, 14:05", "Dec 21, 2025, 14:05"),
            ("fr-CA", "21 déc., 14 h 05", "21 déc. 2025, 14 h 05"),
            ("es", "21 dic, 14:05", "21 dic 2025, 14:05"),
        ] {
            assert_eq!(details(None, None, Some(earlier), tag), day, "{tag}");
            assert_eq!(details(None, None, Some(last_year), tag), year, "{tag}");
        }
        // What isn't known is left out.
        assert_eq!(details(opus, None, None, "fr"), "Claude Opus 5.6");
        assert_eq!(details(None, Some("2 min"), None, "es"), "2 min");
        assert_eq!(details(Some(" "), None, None, "en"), "");
    }

    #[test]
    fn what_started_a_run_says_the_day_and_the_time_as_you_write_them() {
        let zone = TimeZone::fixed(jiff::tz::offset(-5));
        // It's still the 26th in the zone.
        let now: Timestamp = "2026-12-27T03:00:00Z".parse().unwrap();
        let read = |at: &str, tag| {
            let line = format!("Daily \u{b7} {at}");
            let read = start_line(&line, now, &zone, tag);
            read.strip_prefix("Daily \u{b7} ").unwrap().to_owned()
        };
        for (tag, today, yesterday, earlier, last_year) in [
            (
                "en-US",
                "Today at 3:00 AM",
                "Yesterday at 1:05 PM",
                "Dec 21 at 3:00 AM",
                "Dec 21, 2025 at 3:00 AM",
            ),
            (
                "en-GB",
                "Today at 03:00",
                "Yesterday at 13:05",
                "Dec 21 at 03:00",
                "Dec 21, 2025 at 03:00",
            ),
            (
                "fr-CA",
                "Aujourd'hui à 03 h 00",
                "Hier à 13 h 05",
                "21 déc. à 03 h 00",
                "21 déc. 2025 à 03 h 00",
            ),
            (
                "es-US",
                "Hoy a las 3:00 a.m.",
                "Ayer a la 1:05 p.m.",
                "21 dic a las 3:00 a.m.",
                "21 dic 2025 a las 3:00 a.m.",
            ),
        ] {
            assert_eq!(read("2026-12-26 03:00", tag), today);
            assert_eq!(read("2026-12-25 13:05", tag), yesterday);
            assert_eq!(read("2026-12-21 03:00", tag), earlier);
            assert_eq!(read("2025-12-21 03:00", tag), last_year);
        }
        // What an event started names no time.
        for line in ["Transcription ends \u{b7} Standup", "Run now", ""] {
            assert_eq!(start_line(line, now, &zone, "en-US"), line);
        }
    }
}
