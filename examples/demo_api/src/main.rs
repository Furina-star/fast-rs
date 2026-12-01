//! Showcase Task CRUD API built on fast-rs for demos and benchmarking.

use std::sync::{Arc, RwLock};

use fast_rs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize)]
struct Task {
    id: u32,
    title: String,
    done: bool,
}

#[derive(Debug, Deserialize)]
struct CreateTask {
    title: String,
    #[serde(default)]
    done: bool,
}

#[derive(Serialize)]
struct HealthStatus {
    status: &'static str,
}

// Holds the in-memory task list and a monotonic ID counter so deletions never reuse IDs.
struct TaskStore {
    next_id: u32,
    tasks: Vec<Task>,
}

impl TaskStore {
    // Initializes an empty task store starting at ID 1.
    fn new() -> Self {
        Self {
            next_id: 1,
            tasks: Vec::new(),
        }
    }
}

// Reports service readiness as a zero-argument route handler.
#[get("/health")]
async fn health() -> Json<HealthStatus> {
    Json(HealthStatus { status: "ok" })
}

// Returns all tasks currently stored in shared memory.
#[get("/tasks")]
async fn list_tasks(State(store): State<RwLock<TaskStore>>) -> Json<Vec<Task>> {
    let guard = store.read().unwrap_or_else(|e| e.into_inner());
    Json(guard.tasks.clone())
}

// Fetches a single task by numeric ID or returns 404 Not Found.
#[get("/tasks/{id}")]
async fn get_task(
    State(store): State<RwLock<TaskStore>>,
    Path(id): Path<u32>,
) -> Result<Json<Task>, ApiError> {
    let guard = store.read().unwrap_or_else(|e| e.into_inner());
    guard
        .tasks
        .iter()
        .find(|task| task.id == id)
        .cloned()
        .map(Json)
        .ok_or_else(|| ApiError::NotFound(format!("Task {id} not found")))
}

// Validates and appends a new task, returning 201 Created or 422 on blank titles.
#[post("/tasks")]
async fn create_task(
    State(store): State<RwLock<TaskStore>>,
    Json(payload): Json<CreateTask>,
) -> Result<(StatusCode, Json<Task>), ApiError> {
    let title = payload.title.trim();
    if title.is_empty() {
        return Err(ApiError::UnprocessableEntity(
            "Task title must not be empty".into(),
        ));
    }

    let mut guard = store.write().unwrap_or_else(|e| e.into_inner());
    let task = Task {
        id: guard.next_id,
        title: title.to_owned(),
        done: payload.done,
    };
    guard.next_id += 1;
    guard.tasks.push(task.clone());
    Ok((StatusCode::Created, Json(task)))
}

// Removes a task by numeric ID, returning 204 No Content or 404 Not Found.
#[delete("/tasks/{id}")]
async fn delete_task(
    State(store): State<RwLock<TaskStore>>,
    Path(id): Path<u32>,
) -> Result<(StatusCode, &'static str), ApiError> {
    let mut guard = store.write().unwrap_or_else(|e| e.into_inner());
    // Preserve insertion order of remaining tasks when removing an item.
    let Some(idx) = guard.tasks.iter().position(|task| task.id == id) else {
        return Err(ApiError::NotFound(format!("Task {id} not found")));
    };
    guard.tasks.remove(idx);
    Ok((StatusCode::NoContent, ""))
}

// Builds the configured Task CRUD application with fresh in-memory state.
fn build_app() -> App {
    let store = Arc::new(RwLock::new(TaskStore::new()));
    let mut app = App::new();
    app.insert_state(store)
        .register(health())
        .register(list_tasks())
        .register(get_task())
        .register(create_task())
        .register(delete_task());
    app
}

// Starts the demo Task CRUD HTTP server on 127.0.0.1:8080 (or FAST_RS_ADDR).
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr = std::env::var("FAST_RS_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    eprintln!("fast-rs demo_api listening on http://{addr}");
    build_app().run(&addr).await
}

#[cfg(test)]
mod tests {
    use fast_rs::prelude::*;

    use super::build_app;

    // Sends a POST /tasks request with raw JSON bytes against the given App.
    async fn post_task(app: &App, raw_json: &[u8]) -> Response {
        let mut req = Request::new(Method::Post, "/tasks");
        req.headers
            .insert("content-type".into(), "application/json".into());
        req.body = raw_json.to_vec();
        app.dispatch(req).await
    }

    // Verifies the zero-argument /health route returns 200 OK JSON.
    #[tokio::test]
    async fn health_route_returns_ok_json() {
        let app = build_app();
        let res = app.dispatch(Request::new(Method::Get, "/health")).await;
        assert_eq!(res.status, StatusCode::Ok);
        assert_eq!(String::from_utf8(res.body).unwrap(), r#"{"status":"ok"}"#);
    }

    // Verifies full CRUD lifecycle and monotonic task IDs across deletions.
    #[tokio::test]
    async fn crud_lifecycle_and_monotonic_ids() {
        let app = build_app();

        let empty = app.dispatch(Request::new(Method::Get, "/tasks")).await;
        assert_eq!(empty.status, StatusCode::Ok);
        assert_eq!(String::from_utf8(empty.body).unwrap(), "[]");

        let created_one = post_task(&app, br#"{"title":"Build fast-rs"}"#).await;
        assert_eq!(created_one.status, StatusCode::Created);
        assert_eq!(
            String::from_utf8(created_one.body).unwrap(),
            r#"{"id":1,"title":"Build fast-rs","done":false}"#
        );

        let created_two = post_task(&app, br#"{"title":"Run benchmarks","done":true}"#).await;
        assert_eq!(created_two.status, StatusCode::Created);
        assert_eq!(
            String::from_utf8(created_two.body).unwrap(),
            r#"{"id":2,"title":"Run benchmarks","done":true}"#
        );

        let fetched = app.dispatch(Request::new(Method::Get, "/tasks/1")).await;
        assert_eq!(fetched.status, StatusCode::Ok);
        assert_eq!(
            String::from_utf8(fetched.body).unwrap(),
            r#"{"id":1,"title":"Build fast-rs","done":false}"#
        );

        let deleted = app.dispatch(Request::new(Method::Delete, "/tasks/1")).await;
        assert_eq!(deleted.status, StatusCode::NoContent);
        assert!(deleted.body.is_empty());

        let created_three = post_task(&app, br#"{"title":"Record latency"}"#).await;
        assert_eq!(created_three.status, StatusCode::Created);
        assert_eq!(
            String::from_utf8(created_three.body).unwrap(),
            r#"{"id":3,"title":"Record latency","done":false}"#
        );

        let listed = app.dispatch(Request::new(Method::Get, "/tasks")).await;
        assert_eq!(listed.status, StatusCode::Ok);
        assert_eq!(
            String::from_utf8(listed.body).unwrap(),
            r#"[{"id":2,"title":"Run benchmarks","done":true},{"id":3,"title":"Record latency","done":false}]"#
        );
    }

    // Verifies malformed JSON, blank titles, bad path types, and missing IDs map to ApiError codes.
    #[tokio::test]
    async fn error_paths_return_expected_status_codes() {
        let app = build_app();

        let bad_json = post_task(&app, b"{bad json").await;
        assert_eq!(bad_json.status, StatusCode::UnprocessableEntity);

        let blank_title = post_task(&app, br#"{"title":"   "}"#).await;
        assert_eq!(blank_title.status, StatusCode::UnprocessableEntity);

        let bad_id_get = app
            .dispatch(Request::new(Method::Get, "/tasks/not-a-number"))
            .await;
        assert_eq!(bad_id_get.status, StatusCode::BadRequest);

        let bad_id_del = app
            .dispatch(Request::new(Method::Delete, "/tasks/not-a-number"))
            .await;
        assert_eq!(bad_id_del.status, StatusCode::BadRequest);

        let missing_get = app.dispatch(Request::new(Method::Get, "/tasks/999")).await;
        assert_eq!(missing_get.status, StatusCode::NotFound);

        let missing_del = app
            .dispatch(Request::new(Method::Delete, "/tasks/999"))
            .await;
        assert_eq!(missing_del.status, StatusCode::NotFound);
    }

    // Verifies /docs and /openapi.json expose all registered demo routes.
    #[tokio::test]
    async fn openapi_spec_documents_demo_routes() {
        let app = build_app();

        let docs = app.dispatch(Request::new(Method::Get, "/docs")).await;
        assert_eq!(docs.status, StatusCode::Ok);

        let spec = app
            .dispatch(Request::new(Method::Get, "/openapi.json"))
            .await;
        assert_eq!(spec.status, StatusCode::Ok);
        let body = String::from_utf8(spec.body).unwrap();
        assert!(body.contains("\"/health\""));
        assert!(body.contains("\"/tasks\""));
        assert!(body.contains("\"/tasks/{id}\""));
    }
}
