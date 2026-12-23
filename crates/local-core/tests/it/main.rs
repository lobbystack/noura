//! One test binary for the crate's integration tests. Each module was
//! a test binary of its own, so `--test it <module>::` selects its tests.

mod agent_writes;
mod ai_chatgpt;
mod ai_live;
mod ai_provider;
mod ai_provider_failures;
mod ai_provider_thoughts;
mod ai_provider_tools;
mod chat_files;
mod chat_recovery;
mod create_file;
mod credentials;
mod domain;
mod file_copy;
mod file_import;
mod file_version;
mod grants;
mod graph;
mod in_place_rewrites;
mod link_details;
mod links;
mod local_asset_version;
mod new_workspace;
mod online_only;
mod plugin_settings;
mod profile;
mod proxy;
mod query_conformance;
mod raw_markdown_start;
mod recent_notes;
mod remote_image_proxy;
mod run_undo;
mod stage;
mod synced_files;
mod synced_skills;
mod typed_objects;
