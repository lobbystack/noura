# Noura documentation

Browse the public documentation portal at [noura.app/docs](https://noura.app/docs/) for getting-started guides, daily workflows, self-hosting setup, and plugin tutorials. This folder stores the authoritative protocol specifications, architecture notes, security documents, and contributor references checked by CI.

## Start with a guide

Pick the resource that matches your task:

- Public docs portal: visit [noura.app/docs](https://noura.app/docs/) for searchable user, operator, and developer guides.
- Desktop setup: follow the [repository setup instructions](../README.md#try-noura).
- Contributing: read [contributor conventions](../AGENTS.md) and the [desktop verification guide](testing/local-alpha-acceptance.md).
- Writing plugins: start with the [TypeScript author guide](plugins/README.md), the [Rust author guide](plugins/rust.md), or the [interface guides](plugins/interfaces/).
- Self-hosting sync: read the [self-hosting guide](self-hosting.md).
- Testing a release candidate: [click through the finished app](finished-app-tests.md) and compare its screens.
- Publishing releases: follow the [release guide](releasing.md) for signed installers and updates.

## Workspace format specifications

These documents define the public contract for durable workspace files and encrypted sync. `crates/workspace-format` owns parsing and deterministic serialization, and Rust tests verify the shared [conformance fixtures](workspace-format/fixtures/):

- [Workspace format v1](workspace-format/v1.md): manifests, managed Markdown, stable identifiers, plugin settings, chats, skills, and Orbs.
- [Encrypted sync protocol v2](workspace-format/sync-v2.md): cryptographic primitives, device chains, Merkle manifests, padding, live collaboration, and the HTTP API.

## Architecture references

Review these documents before changing component boundaries:

- [Local core](architecture/local-core.md): filesystem safety, atomic writes, credential profiles, and derived SQLite indexing.
- [Plugin runtime](architecture/plugin-runtime.md): Wasmtime execution, capability checks, UI frames, and kernel-or-plugin rules.
- [AI runtime](architecture/ai-runtime.md): provider authorization, tool approval classes, tainted runs, and chat persistence.
- [Orb runtime](architecture/orb-runtime.md): staged workspace execution, OS sandboxing, and the egress proxy.
- [Encrypted synchronization service](architecture/sync-server.md): trust boundary and service layout.

## Design references

Follow these rules when updating desktop interface components:

- [Spacing](design/spacing.md): spacing scale, roles, and enforcing tests.

## Security and provenance

Follow the [security policy](../SECURITY.md) to report vulnerabilities. Review these boundaries and provenance records before modifying dependencies or donor code:

- [Threat model](security/threat-model.md)
- [Dependency audit](security/dependency-audit.md)
- [Source provenance requirements](provenance/README.md)
- [Third-party notices](../THIRD_PARTY_NOTICES.md)
