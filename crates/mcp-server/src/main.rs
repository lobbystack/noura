//! `noura-mcp --workspace <folder>`: Noura's MCP server on its own, as the
//! desktop binary's `mcp` mode serves it. Stdout carries only MCP, and
//! warnings go to stderr.

use std::process::ExitCode;

fn main() -> ExitCode {
    noura_mcp::run(std::env::args_os().skip(1))
}
