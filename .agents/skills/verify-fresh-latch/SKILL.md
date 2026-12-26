---
name: verify-fresh-latch
description: Drive fresh-latch's local PostgreSQL-backed HTTP API with curl and capture reproducible evidence. Use when asked to verify changes to the public catalog, admin product registration, stock addition, or admin API keys against a running server.
---

# Verify fresh-latch

Run from the repository root. Read [the feature map](features/README.md) and the relevant journey. The primary surface is the HTTP API documented in `openapi.yaml`.

## Launch

Use Bash with Cargo, PostgreSQL server and client binaries (`initdb`, `pg_ctl`, `psql`), curl, jq, openssl, and lsof on PATH. On a Mac with the native Supabase runtime from [docs/setup.md](../../../docs/setup.md) already prepared, the PostgreSQL tools are also available in the cached distribution under `~/.supabase/cache/stack/slim-services/postgres/`. Find its `bin/pg_ctl` and put the containing `bin` directory on PATH. This procedure starts a standalone PostgreSQL cluster for each run.

Run the blocks in one Bash process, preferably as a script so any failed assertion triggers cleanup. Use an empty cluster per feature. If either port is occupied, select two free ports by setting `VERIFY_HTTP_PORT` and `VERIFY_DB_PORT` before launch. Keep the ports and scratch directories distinct for concurrent runs.

```bash
set -euo pipefail
umask 077
repo=$PWD
http_port=${VERIFY_HTTP_PORT:-18080}
db_port=${VERIFY_DB_PORT:-15432}
base_url="http://127.0.0.1:$http_port"
for port in "$http_port" "$db_port"; do
  if lsof -nP -iTCP:"$port" -sTCP:LISTEN -t; then
    echo "Port $port is already in use" >&2
    exit 1
  fi
done
test "$http_port" != "$db_port"
CARGO_BUILD_BUILD_DIR='{workspace-root}/target' cargo build --locked --bin fresh-latch
app="$repo/target/debug/fresh-latch"

proof=$(mktemp -d /tmp/fresh-latch-proof.XXXXXX)
scratch=$(mktemp -d /tmp/fresh-latch-run.XXXXXX)
printf 'Evidence: %s\n' "$proof"
cleanup() {
  if [[ -n ${api_pid:-} ]]; then
    kill "$api_pid" 2>/dev/null || true
    wait "$api_pid" 2>/dev/null || true
  fi
  if pg_ctl -D "$scratch/db" status >/dev/null 2>&1; then
    pg_ctl -D "$scratch/db" -m fast -w stop >>"$proof/postgres.log" || return
  fi
  rm -rf -- "$scratch"
  printf 'Removed %s\n' "$scratch" >"$proof/cleanup.txt"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

db_password=$(openssl rand -hex 24)
admin_key=$(openssl rand -hex 24)
printf '%s\n' "$db_password" >"$scratch/pg-password"
initdb -D "$scratch/db" -U verify -A scram-sha-256 \
  --pwfile="$scratch/pg-password" --no-locale -E UTF8 >"$proof/initdb.log"
rm "$scratch/pg-password"
pg_ctl -D "$scratch/db" -l "$proof/postgres.log" \
  -o "-h 127.0.0.1 -p $db_port -k ''" -w start
db_url="postgres://verify:$db_password@127.0.0.1:$db_port/postgres"

cd "$scratch"
app_env() {
  env -i PATH="$PATH" APP_ENV=local APP_DEBUG=false APP_URL="$base_url" \
    "APP_KEY=$app_key" LOG_CHANNEL=stderr DB_CONNECTION=postgres \
    "DATABASE_URL=$db_url" "ADMIN_API_KEY=$admin_key" "$app" "$@"
}
app_key=''
app_key=$(app_env key:generate --show)
app_env migrate >"$proof/migrate.log" 2>&1

# Start the binary directly so $! identifies the server.
env -i PATH="$PATH" APP_ENV=local APP_DEBUG=false APP_URL="$base_url" \
  "APP_KEY=$app_key" LOG_CHANNEL=stderr DB_CONNECTION=postgres \
  "DATABASE_URL=$db_url" "ADMIN_API_KEY=$admin_key" \
  "$app" serve --host 127.0.0.1 --port "$http_port" >"$proof/server.log" 2>&1 &
api_pid=$!
for attempt in {1..30}; do
  if curl -qfsS --noproxy '*' --max-time 1 "$base_url/up" >/dev/null 2>&1; then
    break
  fi
  kill -0 "$api_pid"
  sleep 1
done
```

## Doctor

Run before driving and whenever responses look wrong. Expect the launched PID on the HTTP port, a successful health check, the locked framework version, and a JSON array from the authenticated database-backed list. On a fresh run that array is empty.

```bash
[[ $(lsof -nP -iTCP:"$http_port" -sTCP:LISTEN -t) == "$api_pid" ]]
curl -qfsS --noproxy '*' --max-time 5 "$base_url/up" >"$proof/up.txt"
curl -qfsS --noproxy '*' --max-time 5 "$base_url/api/version" >"$proof/version.json"
framework=$(awk '/^name = "laravel-rust"$/ {getline; print $3}' "$repo/Cargo.lock" | tr -d '"')
jq -e --arg expected "$framework" '.laravel == $expected' "$proof/version.json"
curl -qfsS --noproxy '*' --max-time 5 -H "X-Admin-API-Key: $admin_key" \
  "$base_url/admin/products" >"$proof/doctor-products.json"
jq -e 'type == "array"' "$proof/doctor-products.json"
```

## Drive

Define this helper before running a feature block. Use a unique label for every request. To inspect setup failures, read the migration and server logs in the evidence directory.

```bash
request() {
  local label=$1 expected=$2 method=$3 path=$4 auth=$5 actual
  local -a args=()
  shift 5
  if [[ $auth == admin ]]; then
    args+=(-H "X-Admin-API-Key: $admin_key")
  fi
  if (( $# )); then
    args+=(-H 'Content-Type: application/json' --data-binary "$1")
  fi
  printf '%s %s (auth: %s)\n' "$method" "$path" "$auth" >"$proof/$label.request"
  if (( $# )); then printf '%s\n' "$1" >>"$proof/$label.request"; fi
  actual=$(curl -qsS --noproxy '*' --max-time 10 -X "$method" \
    -H 'Accept: application/json' ${args[@]+"${args[@]}"} \
    -o "$proof/$label.json" -w '%{http_code}' "$base_url$path")
  printf '%s\n' "$actual" >"$proof/$label.status"
  if [[ $actual != "$expected" ]]; then
    printf '%s returned %s, expected %s\n' "$label" "$actual" "$expected" >&2
    return 1
  fi
}
```

## Evidence

Retain the printed `/tmp/fresh-latch-proof.*` directory. Include the feature, expected and actual results, and links to the request, response, and state checks in the report. State which cases ran and list any blockers. Use synthetic fixtures and keep API keys, passwords, and local environment files out of the evidence. Keep mutations on the HTTP user path and use read-only queries to corroborate persisted state where the map calls for it.

## Cleanup

Exit the verification script or shell so the trap stops the API PID and private PostgreSQL cluster and removes the scratch data. Confirm `cleanup.txt` and the journey's request and response files still exist in the evidence directory. If PostgreSQL shutdown fails, use its recorded scratch path and inspect its log before retrying cleanup.

Update the map with [maintain-verification-skill](../maintain-verification-skill/SKILL.md) when an implemented API journey changes.
