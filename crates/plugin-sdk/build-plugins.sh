#!/usr/bin/env bash
# Builds the Rust plugins that the plugin tests load: the hello, Tasks, AI,
# Calendar, Projects, Dictation, Transcription and Links plugins and plugin-host's test plugins, as
# WebAssembly components for wasm32-wasip2.
# They land in target/wasm32-wasip2/debug/, without debug info, which would
# make each component about 20 times larger.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"

CARGO_PROFILE_DEV_DEBUG=false CARGO_PROFILE_DEV_STRIP=debuginfo \
  cargo build --manifest-path "$repo/Cargo.toml" --target wasm32-wasip2 --locked \
  --package ai-plugin --package calendar-plugin --package dictation-plugin --package hello-plugin --package kit-plugin --package links-plugin \
  --package misbehave-plugin --package probe-plugin --package projects-plugin \
  --package recipes-plugin \
  --package tasks-plugin --package transcription-plugin --package uses-files-plugin
