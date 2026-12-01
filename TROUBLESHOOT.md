# fast-rs troubleshooting

Verified 2026-12-01 (Rust 1.99.1, Python 3.12.16, FastAPI 0.165.0, Uvicorn 0.55.0).

## Key Files

| Path | Role |
| :--- | :--- |
| `src/lib.rs` | Root facade crate and `fast_rs::prelude` re-exports |
| `crates/fast-http/` | HTTP types, query parser, CORS helpers, `ApiError`, `/openapi.json`, and `/docs` |
| `crates/fast-extract/` | `FromRequest`, `IntoResponse`, `Path<T>`, `Json<T>`, `State<T>`, and variadic `Handler` |
| `crates/fast-macros/` | `#[get]`, `#[post]`, and `#[delete]` procedural attribute macros |
| `crates/fast-core/` | Zero-copy `httparse` HTTP/1.1 parser, slice router, and Tokio `App::run` server |
| `examples/demo_api/src/main.rs` | Showcase Task CRUD server (`FAST_RS_ADDR`, default `127.0.0.1:8080`) |
| `benchmarks/fastapi_ref/` | Python FastAPI baseline (`main.py`, `test_main.py`, `requirements.txt`, `run_bench.sh`) |

## Common Issues & Fixes

| Symptom | Cause | Fix |
| :--- | :--- | :--- |
| Compile error: `fast-rs route handlers must be declared as 'async fn'` | `#[get]` / `#[post]` / `#[delete]` placed on a synchronous `fn`. | Change `fn handler(...)` to `async fn handler(...)`. |
| Compile error: `the trait bound ...: Handler<...> is not satisfied` | Return type does not implement `IntoResponse`, an argument does not implement `FromRequest`, or handler takes >3 extractors. | Check extractor/return types, or add `impl_handler!(T1, T2, T3, T4);` in `crates/fast-extract/src/handler.rs`. |
| `500` with `{"detail":"Application state not registered"}` | Handler extracts `State<T>` without matching `T` registered on `App`. | Register exact inner type `T` via `app.insert_state(Arc::new(val))` (e.g. `Arc<RwLock<TaskStore>>` matches `State<RwLock<TaskStore>>`). |
| `400` with `{"detail":"Transfer-Encoding is unsupported"}` | Client sent `Transfer-Encoding: chunked`. | Send explicit `Content-Length` headers (`MAX_HEAD_BYTES = 8192`, `MAX_BODY_BYTES = 1048576`). |
| `422` on `POST /tasks` | Malformed JSON body or blank/whitespace `title`. | Pass valid JSON with a non-empty `title`, e.g. `{"title":"Build fast-rs"}`. |
| `Address already in use (os error 98)` | Port `8080` or `8000` is already bound by another process. | Override with `FAST_RS_ADDR=127.0.0.1:8081 cargo run --release -p demo_api` or `FASTRS_PORT=8081 FASTAPI_PORT=8001 ./benchmarks/fastapi_ref/run_bench.sh`. |
| `run_bench.sh`: `'oha' not found` | `oha` is missing from `PATH` and `~/.cargo/bin/oha`. | Run `cargo install oha --locked`. |
| `run_bench.sh`: `'uvicorn' not found` | Python benchmark dependencies not installed. | Run `uv venv benchmarks/fastapi_ref/.venv && uv pip install --python benchmarks/fastapi_ref/.venv/bin/python -r benchmarks/fastapi_ref/requirements.txt`. |
| `/docs` renders blank without internet | Swagger UI assets load from `unpkg.com` CDN. | Connect to the internet for browser UI, or inspect `curl -i http://127.0.0.1:8080/openapi.json` offline. |

## Verification Commands

```bash
cargo check --workspace
cargo test --workspace
cargo doc --workspace --no-deps
./benchmarks/fastapi_ref/.venv/bin/python -m pytest benchmarks/fastapi_ref/test_main.py
./benchmarks/fastapi_ref/run_bench.sh
```
