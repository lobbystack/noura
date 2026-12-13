#!/usr/bin/env bash
# Checks that orb-runtime depends on no UI crate and not on app-core, on
# every target. app-core serves the runtime's commands to Orbs; the runtime
# itself runs on runners and servers without a screen (ADR 0011).
set -euo pipefail

cd "$(dirname "$0")/.."

found="$(cargo tree --locked --package orb-runtime --edges normal,build --target all --prefix none \
  --format '{p}' | sort -u |
  grep -E '^(app-core|app-ui|editor-egui|egui|eframe|epaint|egui-wgpu|egui-winit|winit|wgpu|glyphon|cosmic-text|muda|tray-icon) v' || true)"
if [ -n "$found" ]; then
  echo "error: orb-runtime depends on a UI crate or app-core:"
  echo "$found" | sed 's/^/  /'
  exit 1
fi
echo "orb-runtime dependencies ok"
