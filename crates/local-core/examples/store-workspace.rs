//! A made-up workspace for the Microsoft Store's screenshots, with one
//! screen of it open. `scripts/store-screenshots.ps1` makes one for each
//! picture, starts the installed package on it and photographs the window.
//!
//! Usage: store-workspace <en|fr|es> <screen> <new folder> <app data folder>
//!
//! The screens are `note`, `tasks`, `projects`, `calendar`, `chat` and
//! `transcript`. Everything here is a file Noura reads as it reads yours.

use std::{error::Error, fs, path::Path};

use jiff::{ToSpan as _, Zoned, civil::Date};
use local_core::WorkspaceEngine;
use serde_json::json;

type Outcome = Result<(), Box<dyn Error>>;

/// The end of every ID, after a character that tells objects apart.
const ID: &str = "1jbcdefghjkmnpqrstvwxyz00";

struct Words {
    workspace: &'static str,
    folder: &'static str,
    note: (&'static str, &'static str),
    /// Other notes in the folder.
    notes: [(&'static str, &'static str); 3],
    projects: [(&'static str, &'static str); 2],
    /// Title, status, priority, days until it's due, project.
    tasks: [(&'static str, &'static str, &'static str, i64, usize); 9],
    calendars: [(&'static str, &'static str); 2],
    /// Calendar, title, days from Monday, start hour, hours.
    events: [(usize, &'static str, i64, i8, i64); 11],
    chat: &'static str,
    question: &'static str,
    answer: &'static str,
    meeting: &'static str,
    agenda: &'static str,
    turns: [&'static str; 8],
}

fn words(language: &str) -> Option<Words> {
    Some(match language {
        "en" => Words {
            workspace: "Corner Bakery",
            folder: "Opening",
            note: (
                "Opening week",
                "We open on Saturday at 8. Everyone comes in at 6 for the first bake.\n\n\
                 ## Before Saturday\n\n- [x] Paint the front door\n- [x] Order flour and butter\n\
                 - [ ] Print the menu\n- [ ] Test the card reader\n\n\
                 ## On the counter\n\n| Item | Batch | Price |\n| --- | --- | --- |\n\
                 | Sourdough | 24 | $7 |\n| Croissant | 60 | $4 |\n| Cinnamon roll | 36 | $5 |\n\n\
                 > Keep six loaves back for the neighbors who lent us their oven.\n\n\
                 The full plan is in [[New shop]].\n",
            ),
            notes: [
                (
                    "Flour suppliers",
                    "Two mills deliver on Tuesdays. Ask both for a sample.\n",
                ),
                (
                    "Menu ideas",
                    "- Rye with caraway\n- Almond cake\n- Soup on Fridays\n",
                ),
                (
                    "Sourdough notes",
                    "Feed the starter at 9 and again at 21.\n",
                ),
            ],
            projects: [
                (
                    "New shop",
                    "Open the bakery on the corner, with two people and one oven.\n",
                ),
                (
                    "Winter orders",
                    "Take orders online and bake them the night before.\n",
                ),
            ],
            tasks: [
                ("Print the menu", "todo", "high", 0, 0),
                ("Test the card reader", "in-progress", "high", 0, 0),
                ("Call the flour mill", "todo", "medium", 0, 0),
                ("Hang the sign", "todo", "medium", 0, 0),
                ("Train the weekend team", "in-progress", "medium", 1, 0),
                ("Paint the front door", "done", "medium", -2, 0),
                ("Order flour and butter", "done", "high", -1, 0),
                ("Write the order form", "in-progress", "medium", 5, 1),
                ("Pick the gift boxes", "todo", "low", 8, 1),
            ],
            calendars: [("Bakery", "orange"), ("Personal", "purple")],
            events: [
                (0, "Oven delivery", 0, 9, 2),
                (0, "Tasting with the team", 1, 14, 2),
                (1, "Yoga", 1, 18, 1),
                (0, "Flour delivery", 2, 8, 1),
                (0, "Opening plan", 2, 13, 1),
                (0, "Sign installation", 3, 10, 2),
                (1, "Dinner with Maya", 3, 19, 2),
                (0, "Test bake", 4, 9, 3),
                (0, "Menu photos", 4, 14, 1),
                (0, "Opening day", 5, 8, 6),
                (1, "Family lunch", 6, 12, 2),
            ],
            chat: "Ready for Saturday",
            question: "What's left before we open on Saturday? Add anything I forgot as a task.",
            answer: "Five things are left before **Saturday**:\n\n\
                     1. **Print the menu**, due today\n2. **Test the card reader**, which you started\n\
                     3. **Call the flour mill**, due today\n4. **Hang the sign**, due today\n\
                     5. **Train the weekend team**, due tomorrow\n\n\
                     Your note says to keep six loaves for the neighbors, and no task covered that. \
                     I added **Set aside six loaves**.",
            meeting: "Opening plan",
            agenda: "Who does what on Saturday morning.\n\n## Summary\n\n\
                     - Doors open at 8, and the first bake starts at 6.\n\
                     - Sam runs the counter while Ana stays with the oven.\n\
                     - The menu goes to print today.\n",
            turns: [
                "Let's settle Saturday morning. Doors open at eight.",
                "Then the first bake has to start at six. I can be here at half past five.",
                "Good. You take the oven and Sam takes the counter.",
                "Is the menu ready? People will ask about prices.",
                "It goes to print this afternoon. Three breads, two pastries and coffee.",
                "We should keep some loaves for the neighbors.",
                "Six. I'll put it in the notes.",
                "Then we're set. See you on Saturday.",
            ],
        },
        "fr" => Words {
            workspace: "Boulangerie du coin",
            folder: "Ouverture",
            note: (
                "Semaine d'ouverture",
                "Nous ouvrons samedi à 8 h. Tout le monde arrive à 6 h pour la première fournée.\n\n\
                 ## Avant samedi\n\n- [x] Peindre la porte d'entrée\n\
                 - [x] Commander la farine et le beurre\n- [ ] Imprimer le menu\n\
                 - [ ] Tester le terminal de paiement\n\n\
                 ## Au comptoir\n\n| Produit | Fournée | Prix |\n| --- | --- | --- |\n\
                 | Pain au levain | 24 | 7 $ |\n| Croissant | 60 | 4 $ |\n\
                 | Brioche à la cannelle | 36 | 5 $ |\n\n\
                 > Garder six pains pour les voisins qui nous ont prêté leur four.\n\n\
                 Le plan complet est dans [[Nouvelle boutique]].\n",
            ),
            notes: [
                (
                    "Fournisseurs de farine",
                    "Deux moulins livrent le mardi. Demander un échantillon.\n",
                ),
                (
                    "Idées de menu",
                    "- Seigle au carvi\n- Gâteau aux amandes\n- Soupe le vendredi\n",
                ),
                (
                    "Notes sur le levain",
                    "Nourrir le levain à 9 h, puis à 21 h.\n",
                ),
            ],
            projects: [
                (
                    "Nouvelle boutique",
                    "Ouvrir la boulangerie du coin, à deux et avec un four.\n",
                ),
                (
                    "Pain des fêtes",
                    "Prendre les commandes en ligne et cuire la veille.\n",
                ),
            ],
            tasks: [
                ("Imprimer le menu", "todo", "high", 0, 0),
                (
                    "Tester le terminal de paiement",
                    "in-progress",
                    "high",
                    0,
                    0,
                ),
                ("Appeler le moulin", "todo", "medium", 0, 0),
                ("Poser l'enseigne", "todo", "medium", 0, 0),
                ("Former l'équipe du week-end", "in-progress", "medium", 1, 0),
                ("Peindre la porte d'entrée", "done", "medium", -2, 0),
                ("Commander la farine et le beurre", "done", "high", -1, 0),
                ("Rédiger le bon de commande", "in-progress", "medium", 5, 1),
                ("Choisir les boîtes-cadeaux", "todo", "low", 8, 1),
            ],
            calendars: [("Boulangerie", "orange"), ("Personnel", "purple")],
            events: [
                (0, "Livraison du four", 0, 9, 2),
                (0, "Dégustation en équipe", 1, 14, 2),
                (1, "Yoga", 1, 18, 1),
                (0, "Livraison de farine", 2, 8, 1),
                (0, "Plan d'ouverture", 2, 13, 1),
                (0, "Pose de l'enseigne", 3, 10, 2),
                (1, "Souper avec Maya", 3, 19, 2),
                (0, "Fournée d'essai", 4, 9, 3),
                (0, "Photos du menu", 4, 14, 1),
                (0, "Jour d'ouverture", 5, 8, 6),
                (1, "Dîner en famille", 6, 12, 2),
            ],
            chat: "Prêts pour samedi",
            question: "Que reste-t-il à faire avant l'ouverture de samedi ? Ajoute en tâche ce que j'ai oublié.",
            answer: "Il reste cinq choses avant **samedi** :\n\n\
                     1. **Imprimer le menu**, prévu aujourd'hui\n\
                     2. **Tester le terminal de paiement**, déjà commencé\n\
                     3. **Appeler le moulin**, prévu aujourd'hui\n4. **Poser l'enseigne**, prévu aujourd'hui\n\
                     5. **Former l'équipe du week-end**, prévu demain\n\n\
                     Votre note dit de garder six pains pour les voisins, et aucune tâche n'en parlait. \
                     J'ai ajouté **Mettre six pains de côté**.",
            meeting: "Plan d'ouverture",
            agenda: "Qui fait quoi samedi matin.\n\n## Summary\n\n\
                     - Les portes ouvrent à 8 h et la première fournée commence à 6 h.\n\
                     - Sam tient le comptoir pendant qu'Ana s'occupe du four.\n\
                     - Le menu part à l'impression aujourd'hui.\n",
            turns: [
                "Réglons samedi matin. Les portes ouvrent à huit heures.",
                "Alors la première fournée commence à six heures. Je peux arriver à cinq heures et demie.",
                "Parfait. Tu prends le four et Sam prend le comptoir.",
                "Le menu est prêt ? Les gens vont demander les prix.",
                "Il part à l'impression cet après-midi. Trois pains, deux viennoiseries et du café.",
                "Il faudrait garder quelques pains pour les voisins.",
                "Six. Je l'ajoute aux notes.",
                "Alors tout est prêt. À samedi.",
            ],
        },
        "es" => Words {
            workspace: "Panadería de la esquina",
            folder: "Apertura",
            note: (
                "Semana de apertura",
                "Abrimos el sábado a las 8. Todos llegan a las 6 para la primera hornada.\n\n\
                 ## Antes del sábado\n\n- [x] Pintar la puerta\n- [x] Pedir harina y mantequilla\n\
                 - [ ] Imprimir el menú\n- [ ] Probar el lector de tarjetas\n\n\
                 ## En el mostrador\n\n| Producto | Hornada | Precio |\n| --- | --- | --- |\n\
                 | Pan de masa madre | 24 | 7 $ |\n| Cruasán | 60 | 4 $ |\n| Rollo de canela | 36 | 5 $ |\n\n\
                 > Guardar seis panes para los vecinos que nos prestaron su horno.\n\n\
                 El plan completo está en [[Nueva tienda]].\n",
            ),
            notes: [
                (
                    "Proveedores de harina",
                    "Dos molinos entregan los martes. Pedir una muestra.\n",
                ),
                (
                    "Ideas para el menú",
                    "- Centeno con alcaravea\n- Tarta de almendra\n- Sopa los viernes\n",
                ),
                (
                    "Notas de masa madre",
                    "Alimentar la masa a las 9 y a las 21.\n",
                ),
            ],
            projects: [
                (
                    "Nueva tienda",
                    "Abrir la panadería de la esquina, entre dos y con un horno.\n",
                ),
                (
                    "Pedidos de fiestas",
                    "Tomar pedidos en línea y hornear la noche anterior.\n",
                ),
            ],
            tasks: [
                ("Imprimir el menú", "todo", "high", 0, 0),
                ("Probar el lector de tarjetas", "in-progress", "high", 0, 0),
                ("Llamar al molino", "todo", "medium", 0, 0),
                ("Colgar el letrero", "todo", "medium", 0, 0),
                (
                    "Formar al equipo de fin de semana",
                    "in-progress",
                    "medium",
                    1,
                    0,
                ),
                ("Pintar la puerta", "done", "medium", -2, 0),
                ("Pedir harina y mantequilla", "done", "high", -1, 0),
                (
                    "Redactar el formulario de pedido",
                    "in-progress",
                    "medium",
                    5,
                    1,
                ),
                ("Elegir las cajas de regalo", "todo", "low", 8, 1),
            ],
            calendars: [("Panadería", "orange"), ("Personal", "purple")],
            events: [
                (0, "Entrega del horno", 0, 9, 2),
                (0, "Degustación en equipo", 1, 14, 2),
                (1, "Yoga", 1, 18, 1),
                (0, "Entrega de harina", 2, 8, 1),
                (0, "Plan de apertura", 2, 13, 1),
                (0, "Montaje del letrero", 3, 10, 2),
                (1, "Cena con Maya", 3, 19, 2),
                (0, "Hornada de prueba", 4, 9, 3),
                (0, "Fotos del menú", 4, 14, 1),
                (0, "Día de apertura", 5, 8, 6),
                (1, "Comida familiar", 6, 12, 2),
            ],
            chat: "Listos para el sábado",
            question: "¿Qué falta antes de abrir el sábado? Añade como tarea lo que se me haya olvidado.",
            answer: "Quedan cinco cosas antes del **sábado**:\n\n\
                     1. **Imprimir el menú**, para hoy\n\
                     2. **Probar el lector de tarjetas**, que ya empezaste\n\
                     3. **Llamar al molino**, para hoy\n4. **Colgar el letrero**, para hoy\n\
                     5. **Formar al equipo de fin de semana**, para mañana\n\n\
                     Tu nota dice que guardes seis panes para los vecinos, y ninguna tarea lo incluía. \
                     Añadí **Apartar seis panes**.",
            meeting: "Plan de apertura",
            agenda: "Quién hace qué el sábado por la mañana.\n\n## Summary\n\n\
                     - Las puertas abren a las 8 y la primera hornada empieza a las 6.\n\
                     - Sam atiende el mostrador mientras Ana se ocupa del horno.\n\
                     - El menú va hoy a la imprenta.\n",
            turns: [
                "Organicemos el sábado por la mañana. Las puertas abren a las ocho.",
                "Entonces la primera hornada empieza a las seis. Puedo llegar a las cinco y media.",
                "Bien. Tú te ocupas del horno y Sam del mostrador.",
                "¿Está listo el menú? La gente preguntará los precios.",
                "Va a la imprenta esta tarde. Tres panes, dos bollos y café.",
                "Deberíamos guardar unos panes para los vecinos.",
                "Seis. Lo apunto en las notas.",
                "Entonces está todo. Hasta el sábado.",
            ],
        },
        _ => return None,
    })
}

/// The task the answer says it added.
fn added(language: &str) -> &'static str {
    match language {
        "fr" => "Mettre six pains de côté",
        "es" => "Apartar seis panes",
        _ => "Set aside six loaves",
    }
}

fn main() -> Outcome {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [language, screen, parent, app_data] = arguments.as_slice() else {
        return Err("usage: store-workspace <en|fr|es> <screen> <new folder> <app data>".into());
    };
    let words = words(language).ok_or("the language is en, fr or es")?;
    let (parent, app_data) = (Path::new(parent), Path::new(app_data));
    if parent.exists() {
        return Err("the folder exists; name a new one".into());
    }
    let folder = parent.join(words.workspace);
    fs::create_dir_all(&folder)?;
    let id = WorkspaceEngine::create_with_app_data(&folder, parent.join("index"))?
        .manifest()
        .id;
    turn_plugins_on(&folder)?;
    let today = Zoned::now().date();
    let files = Files { folder: &folder };
    files.notes(&words)?;
    files.work(&words, language, today)?;
    files.calendar(&words, today)?;
    files.chat(&words, language, today)?;
    files.meeting(&words, today)?;
    println!("{}", folder.display());

    let note = format!("{}/{}.md", words.folder, words.note.0);
    let (tab, open) = match screen.as_str() {
        "note" => (json!({ "file": note }), vec![words.folder.to_owned()]),
        "transcript" => (
            json!({ "file": format!("Meetings/{}/Transcript.md", words.meeting) }),
            vec!["Meetings".to_owned(), format!("Meetings/{}", words.meeting)],
        ),
        page @ ("tasks" | "projects" | "calendar" | "chat") => {
            (json!({ "page": format!("plugin:{page}:{page}") }), vec![])
        }
        _ => return Err("no such screen".into()),
    };
    write_json(
        &app_data.join(format!("workspaces/{id}/view-state.json")),
        &json!({
            "version": 2,
            "windows": [{ "tabs": [tab], "active": 0, "expandedFolders": open }],
        }),
    )?;
    write_json(
        &app_data.join("recent-workspaces.json"),
        &json!([{ "workspaceId": id, "path": folder }]),
    )?;
    write_json(
        &app_data.join("preferences.json"),
        &json!({ "language": language, "appearance": "light", "zoom": 125, "spellCheck": false }),
    )?;
    // A provider without a key, so the chat offers its composer. Nothing
    // here ever calls it.
    write_json(
        &app_data.join("ai/providers.json"),
        &json!([{
            "id": "local", "kind": "ollama", "displayName": "Ollama", "model": "llama3",
            "endpoint": null, "credentialRef": null, "enabled": true,
        }]),
    )?;
    Ok(())
}

fn write_json(path: &Path, value: &serde_json::Value) -> Outcome {
    write(path, &serde_json::to_string_pretty(value)?)
}

fn write(path: &Path, text: &str) -> Outcome {
    fs::create_dir_all(path.parent().ok_or("no parent")?)?;
    fs::write(path, text)?;
    Ok(())
}

/// Chats are off in a new workspace.
fn turn_plugins_on(folder: &Path) -> Outcome {
    let path = folder.join(".noura/workspace.yaml");
    let text = fs::read_to_string(&path)?;
    let mut lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.starts_with("- "))
        .collect();
    lines.retain(|line| !line.starts_with("  - ") && !line.starts_with("enabled_plugins"));
    let mut text = lines.join("\n");
    text.push_str("\nenabled_plugins:\n");
    for plugin in [
        "calendar",
        "chat",
        "orbs",
        "projects",
        "tasks",
        "transcription",
    ] {
        text.push_str(&format!("  - {plugin}\n"));
    }
    fs::write(path, text)?;
    Ok(())
}

struct Files<'a> {
    folder: &'a Path,
}

impl Files<'_> {
    /// The object `kind` number `index`, with `properties` as YAML lines.
    fn object(
        &self,
        path: &str,
        kind: &str,
        index: usize,
        properties: &str,
        body: &str,
    ) -> Outcome {
        let id = id(kind, index);
        write(
            &self.folder.join(path),
            &format!(
                "---\nid: {id}\ntype: {kind}\n{properties}created: {CREATED}\nupdated: {CREATED}\n---\n{body}"
            ),
        )
    }

    fn notes(&self, words: &Words) -> Outcome {
        for (index, (title, body)) in [words.note].iter().chain(&words.notes).enumerate() {
            self.object(
                &format!("{}/{title}.md", words.folder),
                "note",
                index,
                "",
                body,
            )?;
        }
        Ok(())
    }

    fn work(&self, words: &Words, language: &str, today: Date) -> Outcome {
        for (index, (title, body)) in words.projects.iter().enumerate() {
            let path = format!("Projects/{title}/{title}.md");
            self.object(&path, "project", index, "status: active\n", body)?;
        }
        let saturday = monday(today)?.checked_add(5.days())?;
        let until = i64::from(today.until(saturday)?.get_days()).max(0);
        let added = (added(language), "todo", "medium", until, 0);
        for (index, task) in words.tasks.iter().chain([&added]).enumerate() {
            let (title, status, priority, days, project) = *task;
            let due = today.checked_add(days.days())?;
            let project = words.projects[project].0;
            let properties = format!(
                "status: {status}\npriority: {priority}\nproject: '[[{}]]'\ndue: {due}\n\
                 kanban_order: a{index}\n",
                project.replace('\'', "''")
            );
            self.object(&format!("Tasks/{title}.md"), "task", index, &properties, "")?;
        }
        Ok(())
    }

    fn calendar(&self, words: &Words, today: Date) -> Outcome {
        for (index, (name, color)) in words.calendars.iter().enumerate() {
            let color = format!("color: {color}\n");
            self.object(
                &format!("Calendars/{name}.md"),
                "calendar",
                index,
                &color,
                "",
            )?;
        }
        let monday = monday(today)?;
        let mut index = 0;
        for (event, (calendar, title, days, hour, hours)) in words.events.iter().enumerate() {
            // Yoga, the flour and the family lunch come back every week.
            let weeks = if [2, 3, 10].contains(&event) {
                -4..=4
            } else {
                0..=0
            };
            for week in weeks {
                let start = monday
                    .checked_add((week * 7 + days).days())?
                    .at(*hour, 0, 0, 0)
                    .to_zoned(jiff::tz::TimeZone::system())?;
                let properties = format!(
                    "calendar: {}\nstart: {}\nend: {}\n",
                    id("calendar", *calendar),
                    time(&start),
                    time(&start.checked_add(hours.hours())?)
                );
                let path = format!("Events/{}/{title}.md", start.date());
                self.object(&path, "event", index, &properties, "")?;
                index += 1;
            }
        }
        Ok(())
    }

    /// A chat as a real run leaves it: the question, the calls that read
    /// the tasks and the note and wrote the new task's file, the answer,
    /// and the record that lets Noura undo the run.
    fn chat(&self, words: &Words, language: &str, today: Date) -> Outcome {
        let (chat, run) = (id("chat", 0), id("orb-run", 0));
        let folder = format!("Chats/bakery--{}", &chat[chat.len() - 6..]);
        self.object(
            &format!("{folder}/chat.md"),
            "chat",
            0,
            &format!(
                "title: {}\nretention: permanent\nretention_days: null\n",
                words.chat
            ),
            "",
        )?;
        let note = format!("{}/{}.md", words.folder, words.note.0);
        let task = format!("Tasks/{}.md", added(language));
        let written = fs::read_to_string(self.folder.join(&task))?;
        let revision = workspace_format::revision(written.as_bytes());
        let calls = [
            (
                "bash",
                json!({ "command": "cat Tasks/*.md" }),
                json!({ "output": "", "exit_code": 0 }),
            ),
            ("read", json!({ "path": note }), json!({ "path": note })),
            (
                "write",
                json!({ "path": task, "content": written }),
                json!({ "path": task, "revision": revision, "created": true }),
            ),
        ];
        let mut messages = vec![("user", String::new(), words.question.to_owned())];
        for (index, (tool, arguments, result)) in calls.iter().enumerate() {
            let call = format!("tool_call_id: call_{index}\ntool_name: {tool}\n");
            messages.push(("tool-call", call.clone(), arguments.to_string()));
            messages.push(("tool-result", call, result.to_string()));
        }
        messages.push(("assistant", String::new(), words.answer.to_owned()));
        for (index, (kind, call, text)) in messages.iter().enumerate() {
            let content = if call.is_empty() {
                "text/markdown"
            } else {
                "application/json"
            };
            let model = if *kind == "assistant" {
                "provider_id: local\nmodel_id: llama3\n"
            } else {
                "provider_id: null\nmodel_id: null\n"
            };
            let call = if call.is_empty() {
                "tool_call_id: null\ntool_name: null\n"
            } else {
                call
            };
            let properties = format!(
                "chat_id: {chat}\nrun_id: {run}\nkind: {kind}\nstatus: completed\n\
                 content_type: {content}\n{model}{call}error_code: null\n\
                 summarizes_through_message_id: null\n"
            );
            self.object(
                &format!("{folder}/messages/{today}/{}.md", id("chat-message", index)),
                "chat-message",
                index,
                &properties,
                &format!("\n{text}"),
            )?;
        }
        let key = |index: usize| index.to_string().repeat(64);
        let mut record = String::new();
        for (index, (tool, ..)) in calls.iter().enumerate() {
            record.push_str(&format!("- `{tool}` · completed · key {}\n", key(index)));
        }
        record.push_str(&format!(
            "- created `{task}` · id {} · to {revision} · key {}\n",
            id("task", words.tasks.len()),
            key(2)
        ));
        self.object(
            &format!("{folder}/Runs/{today}/{run}.md"),
            "orb-run",
            0,
            &format!(
                "orb_id: orb_00000000000000000000000000\nchat_id: {chat}\nstarted_by: you\n\
                 status: succeeded\ntool_calls: 3\nfinished: {CREATED}\n"
            ),
            &record,
        )?;
        fs::create_dir_all(self.folder.join(".noura/undo").join(run))?;
        Ok(())
    }

    fn meeting(&self, words: &Words, today: Date) -> Outcome {
        let start = today
            .at(13, 0, 0, 0)
            .to_zoned(jiff::tz::TimeZone::system())?;
        let folder = format!("Meetings/{}", words.meeting);
        let title = words.meeting;
        self.object(
            &format!("{folder}/{title}.md"),
            "transcription",
            0,
            &format!(
                "start: {}\nend: {}\nattendees: []\n",
                time(&start),
                time(&start.checked_add(4.minutes())?)
            ),
            words.agenda,
        )?;
        // The cursor starts on the empty line, so no turn shows its Markdown.
        let mut body = String::from("\n");
        for (index, turn) in words.turns.iter().enumerate() {
            // Noura writes these two names in every language.
            let speaker = ["Me", "Others"][index % 2];
            let at = 3 + index * 9;
            body.push_str(&format!(
                "**{speaker}** · 00:{:02}:{:02}\n{turn}\n\n",
                at / 60,
                at % 60
            ));
        }
        let link = format!("transcription: '[[{}]]'\n", title.replace('\'', "''"));
        self.object(
            &format!("{folder}/Transcript.md"),
            "transcript",
            0,
            &link,
            body.trim_end(),
        )
    }
}

const CREATED: &str = "2026-11-02T10:00:00Z";

fn id(kind: &str, index: usize) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let digit = |index: usize| char::from(DIGITS[index % DIGITS.len()]);
    format!(
        "{kind}_0{}{}{}",
        &ID[..23],
        digit(index / DIGITS.len()),
        digit(index)
    )
}

fn monday(day: Date) -> Result<Date, jiff::Error> {
    day.checked_sub(i64::from(day.weekday().to_monday_zero_offset()).days())
}

fn time(at: &Zoned) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}
