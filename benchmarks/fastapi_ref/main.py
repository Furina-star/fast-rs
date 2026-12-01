"""Reference Python FastAPI Task CRUD server used as the benchmark baseline."""

from threading import RLock

from fastapi import FastAPI, HTTPException, Response
from pydantic import BaseModel, field_validator


class Task(BaseModel):
    id: int
    title: str
    done: bool = False


class CreateTask(BaseModel):
    title: str
    done: bool = False

    # Rejects empty or whitespace-only titles with HTTP 422 to match fast-rs.
    @field_validator("title")
    @classmethod
    def validate_title(cls, value: str) -> str:
        trimmed = value.strip()
        if not trimmed:
            raise ValueError("Task title must not be empty")
        return trimmed


# Builds a fresh FastAPI application instance with isolated in-memory task state.
def create_app() -> FastAPI:
    api = FastAPI(title="fast-rs FastAPI Baseline", version="0.1.0")
    lock = RLock()
    tasks: list[Task] = []
    next_id = 1

    # Reports service readiness for benchmark startup checks.
    @api.get("/health")
    async def health() -> dict[str, str]:
        return {"status": "ok"}

    # Returns all tasks currently stored in memory.
    @api.get("/tasks")
    async def list_tasks() -> list[Task]:
        with lock:
            return list(tasks)

    # Fetches a single task by numeric ID or raises 404 Not Found.
    @api.get("/tasks/{id}")
    async def get_task(id: int) -> Task:
        with lock:
            for task in tasks:
                if task.id == id:
                    return task
        raise HTTPException(status_code=404, detail=f"Task {id} not found")

    # Appends a validated task with a monotonic ID and returns 201 Created.
    @api.post("/tasks", status_code=201)
    async def create_task(payload: CreateTask) -> Task:
        nonlocal next_id
        with lock:
            task = Task(id=next_id, title=payload.title, done=payload.done)
            next_id += 1
            tasks.append(task)
            return task

    # Deletes a task by numeric ID, returning 204 No Content or 404 Not Found.
    @api.delete("/tasks/{id}", status_code=204)
    async def delete_task(id: int) -> Response:
        with lock:
            for idx, task in enumerate(tasks):
                if task.id == id:
                    tasks.pop(idx)
                    return Response(status_code=204)
        raise HTTPException(status_code=404, detail=f"Task {id} not found")

    return api


app = create_app()
