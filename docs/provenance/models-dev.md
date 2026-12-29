# models.dev: AI provider catalog

Settings lists the AI providers you can connect with only a key from the models.dev catalog, which keeps their addresses and models in one public file. This record names the data taken and the rules Noura applies to it.

## Source

- Repository: https://github.com/anomalyco/models.dev
- Published file: https://models.dev/api.json, built from the repository's `providers/` folder, read on 2026-12-23. `crates/app-core/catalog/ai-providers.date` holds the date of the copy in use. The file names no commit.
- License: MIT, from the repository's `LICENSE` file, "Copyright (c) 2025 models.dev"

## Files taken

| Source | Destination | Changes |
|---|---|---|
| `api.json` | `crates/app-core/catalog/ai-providers.json` | Filtered and reshaped by `scripts/ai-providers.sh`, as listed below. |
| `api.json` | `crates/app-core/catalog/sample/` | 13 models of four providers without their prices and descriptions, plus one invented model, and what the script writes for them. Tests hold the script and the app to it. |

`scripts/ai-providers.sh` downloads `api.json` and writes one entry per provider: its models.dev ID, name, the genai client kind, the base address, a default model, that model's context window, whether Settings lists it first, and its models. Each model keeps its ID, name, context window, whether it calls tools, whether it's made for images, audio or video as `media`, whether it takes images in a request as `images`, its `family`, its `release_date` as `releaseDate`, the levels of reasoning in its `reasoning_options` as `efforts`, whether that reasoning turns off as `turnsOff` or takes a budget of tokens as `budget`, and the most it writes in one answer as `maxOutput`. Until you turn models on or off, Noura uses the name, tool calls, `media`, family and release date to choose the ones it shows: the newest version of each current model that isn't made for media, with the models that the most providers in the catalog offer first. A model with the words `deep research` in its ID, name or family waits too, because it writes reports instead of answering a chat. A model without `images` gets a note in place of a picture. The script drops pricing, the rest of the modalities and the other model fields.

## Changes

- Eleven providers that genai connects to natively keep the kind, default model and display name Settings used before the catalog, and have no address of their own: OpenAI, Anthropic, Google (shown as "Google Gemini"), Groq, DeepSeek, xAI, Together AI, Fireworks AI, Cohere, OpenRouter and Mistral. Settings lists these first. Together AI starts on `deepseek-ai/DeepSeek-V4.1-Flash`, since models.dev dropped `openai/gpt-oss-120b` from its list and Together's model page no longer offers it.
- A provider on `@ai-sdk/openai-compatible` with an HTTPS `api` address uses the `openai` kind at that address. One on `@ai-sdk/openai` uses `openai_resp`, and one on `@ai-sdk/anthropic` uses `anthropic`.
- Five providers with a package of their own and no `api` address use the `openai` kind at the OpenAI-compatible base their documentation gives: Deep Infra, Cerebras, Venice AI, Vercel AI Gateway and AIHubMix. Perplexity stays out, because its Sonar API no longer serves `/chat/completions`.
- Every address ends in `/`, so genai's request paths join onto it.
- The script leaves out GitHub Copilot, which signs in with OAuth; any address that needs a value of your own, such as `${DATABRICKS_HOST}`; any address without HTTPS, since local servers belong under Local or custom; and any provider with no mapping, such as Amazon Bedrock, Azure and Vertex.
- The script leaves out the free models of `opencode`, those that cost 0 in and out: [OpenCode answers them only for its own app](https://opencode.ai/docs/zen/). It keeps the ones of `opencode-go`, which any client can use.
- The entries of `opencode` and `opencode-go` were read again on 2026-12-26 and held against OpenCode's own lists, https://opencode.ai/inference/v1/models and https://opencode.ai/inference/go/v1/models. Neither has SubQ Savant 1.4 Free anymore, and `opencode` has no other SubQ model.
- When two providers share a kind and address, the script keeps the first by ID, since a saved provider couldn't tell them apart.
- A provider's model list keeps the models that output text and aren't marked `deprecated`, sorted by name and then ID. The default model always stays in the list, even when models.dev marks it deprecated or doesn't list it; a model it doesn't list takes its ID as its name.
- A model counts as `media` when its output includes audio or video, or includes images and models.dev gives it the type `image`. Images alone don't count, because models.dev also lists them for some chat models and routers.
- The script keeps a release date only when it reads `YYYY-MM-DD` or `YYYY-MM`.
- The script writes each model on one line, so the file stays near 1.8 MB and a model's change shows as a one-line diff.
- A provider without a fixed model gets the newest model by `release_date` that outputs text, calls tools and isn't deprecated, ties broken by ID, or any text model when none qualifies.

## Downloads by the app

The app downloads `api.json` too, about once a day, while a plugin that uses AI is on and you connected a provider the catalog lists. `crates/app-core/src/ai/model_list.rs` applies the script's rules for models to it and keeps the result in `ai/models.json` in the app data. It reads no address, client kind or key name from a download: those come only from the copy in the app. [The AI runtime](../architecture/ai-runtime.md#the-list-of-models) describes the limits.

## Notice

`THIRD_PARTY_NOTICES.md` carries the MIT notice for the catalog.

The catalog holds 303 providers and 8,356 models as of 2026-12-26. Reviewed on 2026-12-13 for the owner's approval.
