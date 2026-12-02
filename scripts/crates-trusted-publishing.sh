#!/usr/bin/env bash
# Sets up crates.io Trusted Publishing for every publishable crate of both
# workspaces (Cargo.toml and plugins/Cargo.toml): crates.io then accepts
# releases from .github/workflows/package.yml in the crates-io environment of
# celesta-studio/Celesta. A crate that already has that configuration is left
# as it is.
#
# Run it as an owner of the crates, with an API token that has the
# "trusted-publishing" endpoint scope (crates.io: Account Settings > API
# Tokens), and with a verified email address and a linked GitHub account:
#
#   CRATES_IO_TOKEN=... scripts/crates-trusted-publishing.sh
#
# With --trustpub-only, it also has each crate refuse new versions from API
# tokens, so only the release workflow can publish them. With --prune, it also
# deletes each crate's other GitHub configurations, such as the one for
# mika-f/Celesta from before the repository moved to celesta-studio.
set -euo pipefail

owner="celesta-studio"
repository="Celesta"
workflow="package.yml"
environment="crates-io"
api="https://crates.io/api/v1"
user_agent="celesta-release (https://github.com/celesta-studio/Celesta)"

trustpub_only=false
prune=false
for option in "$@"; do
  case "$option" in
    --trustpub-only) trustpub_only=true ;;
    --prune) prune=true ;;
    *)
      echo "usage: $0 [--prune] [--trustpub-only]" >&2
      exit 2
      ;;
  esac
done

: "${CRATES_IO_TOKEN:?Set CRATES_IO_TOKEN to a crates.io API token with the trusted-publishing scope}"

root="$(cd "$(dirname "$0")/.." && pwd)"

request() {
  local method="$1" path="$2"
  shift 2
  curl -sS --fail-with-body -X "$method" -A "$user_agent" \
    -H "Authorization: $CRATES_IO_TOKEN" -H "Content-Type: application/json" \
    "$@" "$api$path"
}

crates="$(
  for manifest in "$root/Cargo.toml" "$root/plugins/Cargo.toml"; do
    cargo metadata --manifest-path "$manifest" --no-deps --format-version 1 |
      jq -r '.packages[] | select(.publish != []) | .name'
  done
)"

for crate in $crates; do
  if ! configs="$(request GET "/trusted_publishing/github_configs?crate=$crate")"; then
    echo "$crate: could not list its configurations (is it on crates.io, and are you an owner?)" >&2
    echo "$configs" >&2
    exit 1
  fi
  # Each configuration as `<id> <match> <owner>/<repo> <workflow> <environment>`,
  # where <match> says whether it is this repository's release workflow.
  listed="$(jq -r --arg owner "$owner" --arg repo "$repository" --arg workflow "$workflow" --arg env "$environment" \
    '.github_configs[] | [.id, ((.repository_owner | ascii_downcase) == ($owner | ascii_downcase)
      and (.repository_name | ascii_downcase) == ($repo | ascii_downcase)
      and .workflow_filename == $workflow and .environment == $env),
      "\(.repository_owner)/\(.repository_name)", .workflow_filename, (.environment // "-")] | join(" ")' <<< "$configs")"
  if grep -q '^[0-9]* true ' <<< "$listed"; then
    echo "$crate: already configured"
  else
    body="$(jq -n --arg crate "$crate" --arg owner "$owner" --arg repo "$repository" \
      --arg workflow "$workflow" --arg env "$environment" \
      '{github_config: {crate: $crate, repository_owner: $owner, repository_name: $repo,
        workflow_filename: $workflow, environment: $env}}')"
    request POST /trusted_publishing/github_configs --data "$body" > /dev/null
    echo "$crate: configured"
  fi
  while read -r id match config; do
    [[ -n "$id" && "$match" == false ]] || continue
    if [[ "$prune" == true ]]; then
      request DELETE "/trusted_publishing/github_configs/$id" > /dev/null
      echo "$crate: removed $config"
    else
      echo "$crate: also trusts $config (--prune removes it)"
    fi
  done <<< "$listed"
  if [[ "$trustpub_only" == true ]]; then
    request PATCH "/crates/$crate" --data '{"crate": {"trustpub_only": true}}' > /dev/null
    echo "$crate: trusted publishing only"
  fi
done
