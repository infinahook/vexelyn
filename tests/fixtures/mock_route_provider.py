#!/usr/bin/env python3
"""Mock provider for the dynamic model-routing E2E."""
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PLAN = {
    "rationale": "single routed task",
    "tasks": [
        {
            "title": "SayHello",
            "description": "answer through the routed model",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "greeting",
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
            self._json({"data": [{"id": "mock-route"}]})
            return
        self._json({"error": "not found"}, 404)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        request = json.loads(self.rfile.read(length) or b"{}")
        messages = request.get("messages", [])
        text = "\n".join(str(message.get("content", "")) for message in messages)
        if "VEXELYN mission orchestrator" in text:
            self._json(answer(json.dumps(PLAN)))
            return
        if "Your task: SayHello" in text:
            self._json(answer("ROUTED_OK model=" + request.get("model", "")))
            return
        self._json(answer("MOCK_OK"))


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
