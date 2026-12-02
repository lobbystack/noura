# models.dev: AI provider catalog

Settings lists the AI providers you can connect with only a key from the models.dev catalog, the one OpenCode uses. This record names the data taken and the rules Noura applies to it.

## Source

- Repository: https://github.com/anomalyco/models.dev
- Commit: `2c4a4d6f113ce6896da3b525829e0f2a250557e8` on the `dev` branch
- Published file: https://models.dev/api.json, built from the repository's `providers/` folder
- License: MIT, from the repository's `LICENSE` file, "Copyright (c) 2025 models.dev"

## Files taken

| Source | Destination | Changes |
|---|---|---|
| `api.json` | `crates/app-core/catalog/ai-providers.json` | Filtered and reshaped by `scripts/ai-providers.sh`, as listed below. |

`scripts/ai-providers.sh` downloads `api.json` and writes one entry per provider: its models.dev ID, name, the genai client kind, the base address, a default model, that model's context window, and whether Settings lists it first. It drops each provider's model list and pricing.

## Changes

- Eleven providers that genai connects to natively keep the kind, default model and display name Settings used before the catalog, and have no address of their own: OpenAI, Anthropic, Google (shown as "Google Gemini"), Groq, DeepSeek, xAI, Together AI, Fireworks AI, Cohere, OpenRouter and Mistral. Settings lists these first.
- A provider on `@ai-sdk/openai-compatible` with an HTTPS `api` address uses the `openai` kind at that address. One on `@ai-sdk/openai` uses `openai_resp`, and one on `@ai-sdk/anthropic` uses `anthropic`.
- Five providers with a package of their own and no `api` address use the `openai` kind at the OpenAI-compatible base their documentation gives: Deep Infra, Cerebras, Venice AI, Vercel AI Gateway and AIHubMix. Perplexity stays out, because its Sonar API no longer serves `/chat/completions`.
- Every address ends in `/`, so genai's request paths join onto it.
- The script leaves out GitHub Copilot, which signs in with OAuth; any address that needs a value of your own, such as `${DATABRICKS_HOST}`; any address without HTTPS, since local servers belong under Local or custom; and any provider with no mapping, such as Amazon Bedrock, Azure and Vertex.
- When two providers share a kind and address, the script keeps the first by ID, since a saved provider couldn't tell them apart.
- A provider without a fixed model gets the newest model by `release_date` that outputs text, calls tools and isn't deprecated, ties broken by ID, or any text model when none qualifies.

## Notice

`THIRD_PARTY_NOTICES.md` carries the MIT notice for the catalog.

Reviewed by the implementing agent on 2026-12-02 for the owner's approval.
