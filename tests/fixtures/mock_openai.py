#!/usr/bin/env python3
"""Threaded OpenAI-compatible mock for SYNTARA mission parallelism tests."""
import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PLAN = {
    "rationale": "Three independent probes.",
    "tasks": [
        {"title": "Probe A", "description": "Independent probe A", "agent_index": 0, "depends_on": [], "expected_output": "A", "idempotent": True, "priority": "normal"},
        {"title": "Probe B", "description": "Independent probe B", "agent_index": 1, "depends_on": [], "expected_output": "B", "idempotent": True, "priority": "normal"},
        {"title": "Probe C", "description": "Independent probe C", "agent_index": 2, "depends_on": [], "expected_output": "C", "idempotent": True, "priority": "normal"},
    ],
}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def do_GET(self):
        if self.path.endswith("/models"):
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(json.dumps({"data": [{"id": "mock-1"}]}).encode())
        else:
            self.send_response(404)
            self.end_headers()

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(length)
        request = json.loads(body or b"{}")
        messages = request.get("messages", [])
        text = "\n".join(str(m.get("content", "")) for m in messages)
        if "Available agents:" in text:
            content = json.dumps(PLAN)
        elif "Task outputs:" in text:
            content = "Rapport final mock : A, B et C terminés."
        elif "Your task:" in text:
            time.sleep(0.9)
            title = "task"
            for line in text.splitlines():
                if line.startswith("Your task:"):
                    title = line
                    break
            content = f"Résultat {title}"
        else:
            content = "ok"
        response = {
            "id": "mock",
            "object": "chat.completion",
            "created": int(time.time()),
            "model": request.get("model", "mock-1"),
            "choices": [{"index": 0, "message": {"role": "assistant", "content": content}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 12, "completion_tokens": 12, "total_tokens": 24},
        }
        data = json.dumps(response).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 8791), Handler).serve_forever()
