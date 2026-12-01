"""Unit tests verifying the Python FastAPI Task CRUD benchmark baseline."""

import sys
from pathlib import Path

from fastapi.testclient import TestClient

# Allow running pytest from either the repository root or parent workspace.
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from benchmarks.fastapi_ref.main import create_app


# Verifies the /health route returns 200 OK JSON matching fast-rs.
def test_health_returns_ok_json() -> None:
    client = TestClient(create_app())
    res = client.get("/health")
    assert res.status_code == 200
    assert res.json() == {"status": "ok"}


# Verifies full CRUD lifecycle and monotonic task IDs across deletions.
def test_crud_lifecycle_and_monotonic_ids() -> None:
    client = TestClient(create_app())

    assert client.get("/tasks").json() == []

    one = client.post("/tasks", json={"title": "Build fast-rs"})
    assert one.status_code == 201
    assert one.json() == {"id": 1, "title": "Build fast-rs", "done": False}

    two = client.post("/tasks", json={"title": "Run benchmarks", "done": True})
    assert two.status_code == 201
    assert two.json() == {"id": 2, "title": "Run benchmarks", "done": True}

    fetched = client.get("/tasks/1")
    assert fetched.status_code == 200
    assert fetched.json() == {"id": 1, "title": "Build fast-rs", "done": False}

    deleted = client.delete("/tasks/1")
    assert deleted.status_code == 204
    assert deleted.content == b""

    three = client.post("/tasks", json={"title": "Record latency"})
    assert three.status_code == 201
    assert three.json() == {"id": 3, "title": "Record latency", "done": False}

    assert client.get("/tasks").json() == [
        {"id": 2, "title": "Run benchmarks", "done": True},
        {"id": 3, "title": "Record latency", "done": False},
    ]


# Verifies validation errors and missing task IDs return 422 and 404.
def test_error_paths_return_expected_status_codes() -> None:
    client = TestClient(create_app())

    bad_json = client.post(
        "/tasks",
        content=b"{bad json",
        headers={"Content-Type": "application/json"},
    )
    assert bad_json.status_code == 422

    blank = client.post("/tasks", json={"title": "   "})
    assert blank.status_code == 422

    bad_id = client.get("/tasks/not-a-number")
    assert bad_id.status_code == 422

    missing_get = client.get("/tasks/999")
    assert missing_get.status_code == 404
    assert missing_get.json() == {"detail": "Task 999 not found"}

    missing_del = client.delete("/tasks/999")
    assert missing_del.status_code == 404
    assert missing_del.json() == {"detail": "Task 999 not found"}
