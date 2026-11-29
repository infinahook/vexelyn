#!/usr/bin/env python3
"""Mock provider: uses a connected app capability discovered in the prompt."""
import json
import re
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PLAN = {
    "rationale": "use the connected app",
    "tasks": [
        {
            "title": "FetchItems",
            "description": "read items through the connected application",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "items",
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


def tool_call(name, arguments):
    return {
        "choices": [
            {
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [
                        {
                            "id": "call_1",
                            "type": "function",
                            "function": {"name": name, "arguments": json.dumps(arguments)},
                        }
                    ],
                },
                "finish_reason": "tool_calls",
            }
        ],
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
            self._json({"data": [{"id": "mock-app"}]})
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
        if "Your task: FetchItems" in text:
            match = re.search(r"connector_id: ([A-Za-z0-9_-]+)", text)
            if "Connected applications" not in text or not match:
                self._json({"error": "connected app capability missing from prompt"}, 500)
                return
            tool_result = next(
                (str(message.get("content", "")) for message in reversed(messages) if message.get("role") == "tool"),
                None,
            )
            if tool_result is not None:
                self._json(answer("APP_RESULT_OK " + tool_result[:300]))
                return
            self._json(tool_call("connector__request", {
                "connector_id": match.group(1),
                "method": "GET",
                "path": "/items",
            }))
            return
        self._json(answer("MOCK_OK"))


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
