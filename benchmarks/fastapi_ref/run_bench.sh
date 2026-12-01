#!/usr/bin/env bash
# Load-test script comparing fast-rs against the Python FastAPI baseline with oha.

set -euo pipefail

# Prints CLI usage and configurable environment variables.
usage() {
    cat <<'EOF'
Usage: ./benchmarks/fastapi_ref/run_bench.sh [--help]

Environment variables:
  REQUESTS      Total HTTP requests per target (default: 10000)
  CONCURRENCY   Concurrent client connections (default: 50)
  FASTAPI_PORT  Port for Python FastAPI baseline (default: 8000)
  FASTRS_PORT   Port for Rust fast-rs demo_api (default: 8080)
EOF
}

if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
    usage
    exit 0
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
REQUESTS="${REQUESTS:-10000}"
CONCURRENCY="${CONCURRENCY:-50}"
FASTAPI_PORT="${FASTAPI_PORT:-8000}"
FASTRS_PORT="${FASTRS_PORT:-8080}"

FASTAPI_PID=""
FASTRS_PID=""

# Terminates any background server processes spawned by this benchmark run.
cleanup() {
    if [[ -n "$FASTAPI_PID" ]] && kill -0 "$FASTAPI_PID" 2>/dev/null; then
        kill "$FASTAPI_PID" 2>/dev/null || true
        wait "$FASTAPI_PID" 2>/dev/null || true
    fi
    if [[ -n "$FASTRS_PID" ]] && kill -0 "$FASTRS_PID" 2>/dev/null; then
        kill "$FASTRS_PID" 2>/dev/null || true
        wait "$FASTRS_PID" 2>/dev/null || true
    fi
}
trap cleanup EXIT INT TERM

# Resolves oha from PATH or ~/.cargo/bin.
find_oha() {
    if command -v oha >/dev/null 2>&1; then
        command -v oha
    elif [[ -x "$HOME/.cargo/bin/oha" ]]; then
        printf '%s\n' "$HOME/.cargo/bin/oha"
    else
        echo "Error: 'oha' not found. Install it with: cargo install oha" >&2
        exit 1
    fi
}

# Resolves uvicorn from benchmarks/fastapi_ref/.venv first, then PATH.
find_uvicorn() {
    if [[ -x "$ROOT_DIR/benchmarks/fastapi_ref/.venv/bin/uvicorn" ]]; then
        printf '%s\n' "$ROOT_DIR/benchmarks/fastapi_ref/.venv/bin/uvicorn"
    elif command -v uvicorn >/dev/null 2>&1; then
        command -v uvicorn
    else
        echo "Error: 'uvicorn' not found. Install benchmarks/fastapi_ref/requirements.txt in a venv." >&2
        exit 1
    fi
}

# Polls GET /health until the target server accepts connections or times out.
wait_for_server() {
    local base_url="$1"
    local label="$2"
    local attempts=0

    while ! curl -fsS "${base_url}/health" >/dev/null 2>&1; do
        attempts=$((attempts + 1))
        if ((attempts >= 50)); then
            echo "Error: ${label} failed to become ready at ${base_url}" >&2
            exit 1
        fi
        sleep 0.1
    done
}

# Seeds identical sample tasks so GET /tasks serializes realistic JSON on both servers.
seed_tasks() {
    local base_url="$1"
    curl -fsS -X POST "${base_url}/tasks" \
        -H "Content-Type: application/json" \
        -d '{"title":"Build fast-rs"}' >/dev/null
    curl -fsS -X POST "${base_url}/tasks" \
        -H "Content-Type: application/json" \
        -d '{"title":"Run benchmarks","done":true}' >/dev/null
}

OHA_BIN="$(find_oha)"
UVICORN_BIN="$(find_uvicorn)"

cd "$ROOT_DIR"

echo "==> Building fast-rs demo_api (--release)..."
cargo build --release -p demo_api

FASTAPI_URL="http://127.0.0.1:${FASTAPI_PORT}"
echo ""
echo "==> Starting Python FastAPI baseline on ${FASTAPI_URL}..."
"$UVICORN_BIN" benchmarks.fastapi_ref.main:app \
    --host 127.0.0.1 \
    --port "$FASTAPI_PORT" >/dev/null 2>&1 &
FASTAPI_PID="$!"

wait_for_server "$FASTAPI_URL" "Python FastAPI"
seed_tasks "$FASTAPI_URL"
"$OHA_BIN" -n 200 -c 10 --no-tui "${FASTAPI_URL}/tasks" >/dev/null

echo "==> Benchmarking Python FastAPI (${REQUESTS} requests, ${CONCURRENCY} concurrent)..."
"$OHA_BIN" -n "$REQUESTS" -c "$CONCURRENCY" --no-tui "${FASTAPI_URL}/tasks"

kill "$FASTAPI_PID" 2>/dev/null || true
wait "$FASTAPI_PID" 2>/dev/null || true
FASTAPI_PID=""

FASTRS_URL="http://127.0.0.1:${FASTRS_PORT}"
echo ""
echo "==> Starting Rust fast-rs demo_api on ${FASTRS_URL}..."
FAST_RS_ADDR="127.0.0.1:${FASTRS_PORT}" "$ROOT_DIR/target/release/demo_api" >/dev/null 2>&1 &
FASTRS_PID="$!"

wait_for_server "$FASTRS_URL" "Rust fast-rs"
seed_tasks "$FASTRS_URL"
"$OHA_BIN" -n 200 -c 10 --no-tui "${FASTRS_URL}/tasks" >/dev/null

echo "==> Benchmarking Rust fast-rs (${REQUESTS} requests, ${CONCURRENCY} concurrent)..."
"$OHA_BIN" -n "$REQUESTS" -c "$CONCURRENCY" --no-tui "${FASTRS_URL}/tasks"
