#!/usr/bin/env bash
# Writes crates/app-core/catalog/ai-providers.json, the AI providers
# Settings offers to connect with only a key, from the models.dev
# catalog, which lists each provider's address and models in one file.
# Pass a saved copy of api.json, and the day it was saved if not today, to
# work offline; otherwise it downloads https://models.dev/api.json. Every
# provider it leaves out goes to stderr with the reason. docs/provenance/models-dev.md describes the rules.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
out="${NOURA_CATALOG_OUT:-$repo/crates/app-core/catalog/ai-providers.json}"

for tool in curl jq; do
  if ! command -v "$tool" >/dev/null; then
    echo "$tool isn't installed." >&2
    exit 1
  fi
done

day="${2:-$(date -u +%F)}"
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
  # the model or deprecation pages of its provider on 2026-11-27, or for
  # Together AI on 2026-12-13, and none is one local-core lists in
  # RETIRED_MODELS. A pinned model must be one models.dev lists, or the
  # script stops. A null model takes the default below.
  def natives: {
    "openai":       {kind: "openai",      name: "OpenAI",        model: "gpt-6-luna"},
    "anthropic":    {kind: "anthropic",   name: "Anthropic",     model: "claude-sonnet-5-5"},
    "google":       {kind: "gemini",      name: "Google Gemini", model: "gemini-4-hydrogen"},
    "groq":         {kind: "groq",        name: "Groq",          model: "openai/gpt-oss-120b"},
    "deepseek":     {kind: "deepseek",    name: "DeepSeek",      model: "deepseek-flash"},
    "xai":          {kind: "xai",         name: "xAI",           model: "grok-4.3"},
    "togetherai":   {kind: "together",    name: "Together AI",   model: "deepseek-ai/DeepSeek-V4.1-Flash"},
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

  # Whether a model is made for images, audio or video. models.dev also
  # gives some chat models images as output, such as a router that can pick
  # an image model, so for images its type has to say so too.
  def media: (.modalities.output // []) as $out
    | ($out | index("audio")) != null or ($out | index("video")) != null
      or (($out | index("image")) != null and .type == "image");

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

  # The levels of reasoning a model takes by name, from least to most.
  def efforts: [(.reasoning_options // [])[] | select(.type == "effort") | (.values // [])[]] as $has
    | [("none", "minimal", "low", "medium", "high", "xhigh", "max") | select(. as $level | $has | index($level))];

  # Whether models.dev gives a model the reasoning option `$type`.
  def reasons($type): any((.reasoning_options // [])[]; .type == $type);

  # The most tokens a model writes in one answer.
  def output: (.limit.output // 0) as $o
    | if $o > 0 and $o < 4294967296 then $o else null end;

  # One model as the catalog keeps it: its ID, name, context window,
  # whether it calls tools, whether it is made for media, whether it takes
  # images, its family, its release date, the levels it reasons at, whether
  # its reasoning turns off, whether it takes a budget of tokens for it, and
  # the most it writes. Noura uses the name, the tools, the media, the family
  # and the date to choose the models it shows at first. The app reads
  # downloads by the same rules in crates/app-core/src/ai/model_list.rs.
  def entry_model:
    .id as $model_id
    | {id: .id, name: ((.name // .id) | sub(" *\\(latest\\)"; "") | gsub("\\s+"; " ") | sub("^ "; "") | sub(" $"; "") | if . == "" then $model_id else . end)}
    + (context(.) as $c | if $c then {contextWindow: $c} else {} end)
    + (if .tool_call == true then {toolCall: true} else {} end)
    + (if media then {media: true} else {} end)
    + (if ((.modalities.input // []) | index("image")) != null then {images: true} else {} end)
    + (if (.family | type) == "string" and .family != "" then {family: .family} else {} end)
    + (if (.release_date | type) == "string"
          and (.release_date | test("^[0-9]{4}-[0-9]{2}(-[0-9]{2})?$"))
       then {releaseDate: .release_date} else {} end)
    + (efforts as $e | if ($e | length) > 0 then {efforts: $e} else {} end)
    + (if reasons("toggle") then {turnsOff: true} else {} end)
    + (if reasons("budget_tokens") then {budget: true} else {} end)
    + (output as $o | if $o then {maxOutput: $o} else {} end);

  # The text models that are not deprecated, by name, and the default
  # model `$default` even when models.dev lists it as deprecated or not at
  # all.
  def entry_models($default):
    [.models | to_entries[] | .value + {id: .key}
     | select(text_out and .status != "deprecated" and .id != $default.id)
     | entry_model]
    + [$default | entry_model]
    | sort_by((.name | ascii_downcase), .id);

  # OpenCode answers its free models only for OpenCode itself, as
  # https://opencode.ai/docs/zen/ says. OpenCode Go serves its own to any client.
  def reachable($id):
    if $id == "opencode" then
      .models |= with_entries(select((.value.cost.input == 0 and .value.cost.output == 0) | not))
    else . end;

  to_entries
  | map(
      .key as $id | (.value | reachable($id)) as $p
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
          | (if $m.model == null then $default
             elif $p.models[$m.model] then $p.models[$m.model] + {id: $m.model}
             else error("models.dev no longer lists \($m.model), the model pinned for \($id)")
             end) as $model
          | if $model == null then {id: $id, excluded: "no text model"}
            else {
              id: $id,
              name: ($m.name // $p.name),
              kind: $m.kind,
              endpoint: $m.endpoint,
              model: $model.id,
              contextWindow: context($model),
              featured: ($m.featured // false),
              models: ($p | entry_models($model))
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
# Indented like `jq .`, but with each model on one line, so the file
# stays small and a model's change is a one-line diff.
jq -r '
  def field: "    \(.key | tojson): \(.value | tojson)";
  def provider:
    ([to_entries[] | select(.key != "models") | field]
     + ["    \"models\": [\n"
        + ([.models[] | "      " + tojson] | join(",\n"))
        + "\n    ]"])
    | "  {\n" + join(",\n") + "\n  }";
  "[\n" + ([.kept | sort_by((.name | ascii_downcase), .id)[] | provider] | join(",\n")) + "\n]"
' "$work/deduped.json" > "$out"
# The app prefers whichever is newer: this copy or its last download.
printf '%s\n' "$day" > "${out%.json}.date"
echo "Wrote $(jq length "$out") providers to ${out#"$repo/"}." >&2
