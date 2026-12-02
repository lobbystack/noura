#!/usr/bin/env bash
# Writes crates/app-core/catalog/ai-providers.json, the AI providers
# Settings offers to connect with only a key, from the models.dev catalog
# OpenCode uses. Pass a saved copy of api.json to work offline; otherwise
# it downloads https://models.dev/api.json. Every provider it leaves out
# goes to stderr with the reason. docs/provenance/models-dev.md describes
# the rules.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
out="$repo/crates/app-core/catalog/ai-providers.json"

for tool in curl jq; do
  if ! command -v "$tool" >/dev/null; then
    echo "$tool isn't installed." >&2
    exit 1
  fi
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
if [ $# -ge 1 ]; then
  cp "$1" "$work/api.json"
else
  curl -fsSL https://models.dev/api.json -o "$work/api.json"
fi

# Each provider becomes {entry} or {excluded: reason}.
jq '
  # Providers genai connects to natively, with the name Settings shows and
  # the model a new connection uses. Each pinned model was checked against
  # the model or deprecation pages of its provider on 2026-11-27, and none is
  # one local-core lists in RETIRED_MODELS. A null model takes the default
  # below.
  def natives: {
    "openai":       {kind: "openai",      name: "OpenAI",        model: "gpt-6-luna"},
    "anthropic":    {kind: "anthropic",   name: "Anthropic",     model: "claude-sonnet-5-5"},
    "google":       {kind: "gemini",      name: "Google Gemini", model: "gemini-4-hydrogen"},
    "groq":         {kind: "groq",        name: "Groq",          model: "openai/gpt-oss-120b"},
    "deepseek":     {kind: "deepseek",    name: "DeepSeek",      model: "deepseek-flash"},
    "xai":          {kind: "xai",         name: "xAI",           model: "grok-4.3"},
    "togetherai":   {kind: "together",    name: "Together AI",   model: "openai/gpt-oss-120b"},
    "fireworks-ai": {kind: "fireworks",   name: "Fireworks AI",  model: "accounts/fireworks/models/deepseek-v4p1-flash"},
    "cohere":       {kind: "cohere",      name: "Cohere",        model: "command-a-03-2025"},
    "openrouter":   {kind: "open_router", name: "OpenRouter",    model: "openrouter/auto"},
    "mistral":      {kind: "mistral",     name: "Mistral",       model: "mistral-small-latest"}
  };

  # OpenAI-compatible bases for providers models.dev gives a package of
  # their own and no address, each checked against the provider docs.
  def compatible: {
    "deepinfra": "https://api.deepinfra.com/v1/openai/",
    "cerebras":  "https://api.cerebras.ai/v1/",
    "venice":    "https://api.venice.ai/api/v1/",
    "vercel":    "https://ai-gateway.vercel.sh/v1/",
    "aihubmix":  "https://aihubmix.com/v1/"
  };

  def text_out: ((.modalities.output // []) | index("text")) != null;

  # The newest text model that calls tools and is not deprecated, or any
  # text model when none does.
  def default_model:
    [.models | to_entries[] | .value + {id: .key}] as $all
    | ([$all[] | select(text_out and .tool_call == true and .status != "deprecated")]
       | if length > 0 then . else [$all[] | select(text_out)] end)
    | if length > 0 then
        (map(.release_date // "") | max) as $latest
        | map(select((.release_date // "") == $latest)) | sort_by(.id) | .[0]
      else null end;

  def context($model): ($model.limit.context // 0) as $c
    | if $c > 0 and $c < 4294967296 then $c else null end;

  def slash: if endswith("/") then . else . + "/" end;

  to_entries
  | map(
      .key as $id | .value as $p
      | (if natives[$id] then
           natives[$id] as $n
           | {kind: $n.kind, endpoint: null, name: $n.name, featured: true, model: $n.model}
         elif $id == "github-copilot" then {excluded: "signs in with OAuth, not a key"}
         elif compatible[$id] then {kind: "openai", endpoint: compatible[$id]}
         elif $p.api == null then {excluded: "no mapping for \($p.npm) without an address"}
         elif ($p.api | contains("${")) then {excluded: "address needs your own value: \($p.api)"}
         elif ($p.api | startswith("https://") | not) then {excluded: "not HTTPS, belongs under Local or custom: \($p.api)"}
         elif $p.npm == "@ai-sdk/openai-compatible" then {kind: "openai", endpoint: ($p.api | slash)}
         elif $p.npm == "@ai-sdk/openai" then {kind: "openai_resp", endpoint: ($p.api | slash)}
         elif $p.npm == "@ai-sdk/anthropic" then {kind: "anthropic", endpoint: ($p.api | slash)}
         else {excluded: "no mapping for \($p.npm)"}
         end) as $m
      | if $m.excluded then {id: $id, excluded: $m.excluded}
        else
          ($p | default_model) as $default
          | (if $m.model then ($p.models[$m.model] // {}) + {id: $m.model} else $default end) as $model
          | if $model == null then {id: $id, excluded: "no text model"}
            else {
              id: $id,
              name: ($m.name // $p.name),
              kind: $m.kind,
              endpoint: $m.endpoint,
              model: $model.id,
              contextWindow: context($model),
              featured: ($m.featured // false)
            } end
        end
    )
  | sort_by(.id)
' "$work/api.json" > "$work/mapped.json"

# Two entries at the same kind and address can't be told apart once saved:
# keep the first by ID.
jq '
  reduce (.[] | select(.excluded == null)) as $e ({seen: {}, kept: [], dropped: []};
    ([$e.kind, ($e.endpoint // "")] | tojson) as $key
    | if .seen[$key] then .dropped += [{id: $e.id, excluded: "same address as \(.seen[$key])"}]
      else .seen[$key] = $e.id | .kept += [$e] end)
' "$work/mapped.json" > "$work/deduped.json"

jq -r '
  ([.[] | select(.excluded)] + input.dropped)
  | sort_by(.excluded, .id)[]
  | "excluded \(.id): \(.excluded)"
' "$work/mapped.json" "$work/deduped.json" >&2

mkdir -p "$(dirname "$out")"
jq '.kept | sort_by((.name | ascii_downcase), .id)' "$work/deduped.json" > "$out"
echo "Wrote $(jq length "$out") providers to ${out#"$repo/"}." >&2
