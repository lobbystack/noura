# models.dev: AI provider catalog

Settings lists the AI providers you can connect with only a key from the models.dev catalog, the one OpenCode uses. This record names the data taken and the rules Noura applies to it.

## Source

- Repository: https://github.com/anomalyco/models.dev
- Commit: `e1090faded1c2470786affc18521db9d2d168853` on the `dev` branch, read on 2026-12-13
- Published file: https://models.dev/api.json, built from the repository's `providers/` folder
- License: MIT, from the repository's `LICENSE` file, "Copyright (c) 2025 models.dev"

## Files taken

| Source | Destination | Changes |
|---|---|---|
| `api.json` | `crates/app-core/catalog/ai-providers.json` | Filtered and reshaped by `scripts/ai-providers.sh`, as listed below. |

`scripts/ai-providers.sh` downloads `api.json` and writes one entry per provider: its models.dev ID, name, the genai client kind, the base address, a default model, that model's context window, whether Settings lists it first, and its models. Each model keeps its ID, name, context window, whether it calls tools, its `family` and its `release_date` as `releaseDate`. Settings uses the family and date to choose which models to show before you choose, as OpenCode does. The script drops pricing, modalities and the other model fields.

## Changes

- Eleven providers that genai connects to natively keep the kind, default model and display name Settings used before the catalog, and have no address of their own: OpenAI, Anthropic, Google (shown as "Google Gemini"), Groq, DeepSeek, xAI, Together AI, Fireworks AI, Cohere, OpenRouter and Mistral. Settings lists these first. Together AI starts on `deepseek-ai/DeepSeek-V4.1-Flash`, since models.dev dropped `openai/gpt-oss-120b` from its list and Together's model page no longer offers it.
- A provider on `@ai-sdk/openai-compatible` with an HTTPS `api` address uses the `openai` kind at that address. One on `@ai-sdk/openai` uses `openai_resp`, and one on `@ai-sdk/anthropic` uses `anthropic`.
- Five providers with a package of their own and no `api` address use the `openai` kind at the OpenAI-compatible base their documentation gives: Deep Infra, Cerebras, Venice AI, Vercel AI Gateway and AIHubMix. Perplexity stays out, because its Sonar API no longer serves `/chat/completions`.
- Every address ends in `/`, so genai's request paths join onto it.
- The script leaves out GitHub Copilot, which signs in with OAuth; any address that needs a value of your own, such as `${DATABRICKS_HOST}`; any address without HTTPS, since local servers belong under Local or custom; and any provider with no mapping, such as Amazon Bedrock, Azure and Vertex.
- When two providers share a kind and address, the script keeps the first by ID, since a saved provider couldn't tell them apart.
- A provider's model list keeps the models that output text and aren't marked `deprecated`, sorted by name and then ID. The default model always stays in the list, even when models.dev marks it deprecated or doesn't list it; a model it doesn't list takes its ID as its name.
- The script keeps a release date only when it reads `YYYY-MM-DD` or `YYYY-MM`.
- The script writes each model on one line, so the file stays near 1.2 MB and a model's change shows as a one-line diff.
- A provider without a fixed model gets the newest model by `release_date` that outputs text, calls tools and isn't deprecated, ties broken by ID, or any text model when none qualifies.

## Notice

`THIRD_PARTY_NOTICES.md` carries the MIT notice for the catalog.

The catalog holds 303 providers and 7,790 models as of 2026-12-13. Noura reads each model's context window from it when it has no window of its own for the model. Reviewed on 2026-12-13 for the owner's approval.
