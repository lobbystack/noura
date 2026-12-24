//! A test plugin like the reading list a person might have the AI build: it
//! keeps each book as a file of the `book` type, shows them on a page, and
//! offers AI assistants tools. `add_book` and `list_books` do what they
//! say. `share_list`, `buy_book` and `tidy` only answer, and declare an
//! external effect, spending and nothing at all.

use plugin_sdk::{
    Node, ObjectType, Page, Plugin, Tool, ToolEffect, View,
    objects::{self, NewObject},
};
use serde_json::{Value, json};

struct ReadingList;

impl Plugin for ReadingList {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: "books".into(),
            title: "Reading list".into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        let mut view = View::panel("root", Some("Reading list"));
        for (index, book) in objects::list("book").unwrap_or_default().iter().enumerate() {
            view.text(View::ROOT, &format!("book-{index}"), &book.title);
        }
        view.into_nodes()
    }

    fn object_types() -> Vec<ObjectType> {
        vec![ObjectType {
            name: "book".into(),
            schema: r#"{"properties":[{"name":"author","kind":"string","default":""}]}"#.into(),
        }]
    }

    fn tools() -> Vec<Tool> {
        let titled = r#"{"type":"object","properties":{"title":{"type":"string","minLength":1},"author":{"type":"string"}},"required":["title"],"additionalProperties":false}"#;
        let plain = r#"{"type":"object","additionalProperties":false}"#;
        let tool = |name: &str, description: &str, schema: &str, effect| Tool {
            name: name.into(),
            description: description.into(),
            input_schema: schema.into(),
            effect,
            idempotency: None,
        };
        vec![
            tool(
                "add_book",
                "Adds a book to the reading list.",
                titled,
                Some(ToolEffect::Change),
            ),
            tool(
                "list_books",
                "Lists the books on the reading list.",
                plain,
                Some(ToolEffect::Read),
            ),
            tool(
                "share_list",
                "Posts the reading list.",
                plain,
                Some(ToolEffect::External),
            ),
            tool(
                "buy_book",
                "Orders a book.",
                titled,
                Some(ToolEffect::Spend),
            ),
            tool("tidy", "Tidies the reading list.", plain, None),
        ]
    }

    fn call_tool(name: String, arguments: String, _key: Option<String>) -> Result<String, String> {
        let arguments: Value =
            serde_json::from_str(&arguments).map_err(|error| error.to_string())?;
        match name.as_str() {
            "add_book" => {
                let author = arguments["author"].as_str().unwrap_or_default();
                let book = objects::create(&NewObject {
                    object_type: "book".into(),
                    title: arguments["title"].as_str().unwrap_or_default().into(),
                    path: None,
                    body: String::new(),
                    properties: json!({ "author": author }).to_string(),
                })
                .map_err(|error| format!("{error:?}"))?;
                Ok(json!({ "id": book.id }).to_string())
            }
            "list_books" => {
                let books = objects::list("book").map_err(|error| format!("{error:?}"))?;
                let titles: Vec<&str> = books.iter().map(|book| book.title.as_str()).collect();
                Ok(json!(titles).to_string())
            }
            other => Ok(json!({ "did": other }).to_string()),
        }
    }
}

plugin_sdk::export!(ReadingList);
