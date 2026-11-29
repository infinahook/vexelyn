#!/usr/bin/env python3
"""Mock provider for the replanning E2E.

First planner call -> one non-idempotent task that always fails.
Replan planner call -> one replacement task that succeeds.
"""
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PLAN_DOOMED = {
    "rationale": "doomed plan",
    "tasks": [
        {
            "title": "Doomed",
            "description": "this task fails at the provider boundary",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "failure",
            "idempotent": False,
            "priority": "normal",
        }
    ],
}

PLAN_RECOVERED = {
    "rationale": "recovered plan",
    "tasks": [
        {
            "title": "Recovered",
            "description": "replacement task after the failure",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "success",
            "idempotent": True,
            "priority": "normal",
        }
    ],
}


def answer(text):
    return {
        "choices": [{"message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 5, "completion_tokens": 5},
    }


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def _json(self, payload, status=200):
        body = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path.endswith("/models"):
            self._json({"data": [{"id": "mock-replan"}]})
            return
        self._json({"error": "not found"}, 404)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        request = json.loads(self.rfile.read(length) or b"{}")
        messages = request.get("messages", [])
        text = "\n".join(str(message.get("content", "")) for message in messages)
        if "VEXELYN mission orchestrator" in text:
            plan = PLAN_RECOVERED if "Previous attempt" in text else PLAN_DOOMED
            self._json(answer(json.dumps(plan)))
            return
        if "Your task: Doomed" in text:
            self._json({"error": "doomed task fails"}, 500)
            return
        if "Your task: Recovered" in text:
            self._json(answer("RECOVERED_OK"))
            return
        self._json(answer("MOCK_OK"))


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
