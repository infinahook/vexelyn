#!/usr/bin/env python3
"""Mock provider for the evidence-arbitration E2E: one written artifact task and
one text-only task with equal ledger status."""
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ARTIFACT = os.environ.get("MOCK_ARTIFACT", "/tmp/mock-arbitration-artifact.md")

PLAN = {
    "rationale": "one artifact, one text",
    "tasks": [
        {
            "title": "WriteA",
            "description": "write an artifact",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "artifact",
            "idempotent": True,
            "priority": "normal",
        },
        {
            "title": "TextB",
            "description": "produce text only",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "text",
            "idempotent": True,
            "priority": "normal",
        },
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
            self._json({"data": [{"id": "mock-arbitration"}]})
            return
        self._json({"error": "not found"}, 404)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        request = json.loads(self.rfile.read(length) or b"{}")
        messages = request.get("messages", [])
        text = "\n".join(str(message.get("content", "")) for message in messages)
        has_tool_result = any(message.get("role") == "tool" for message in messages)
        if "VEXELYN mission orchestrator" in text:
            self._json(answer(json.dumps(PLAN)))
            return
        if "Your task: WriteA" in text:
            if has_tool_result:
                self._json(answer("A_WRITTEN"))
            else:
                self._json(tool_call("fs__write", {"path": ARTIFACT, "content": "# A\n"}))
            return
        if "Your task: TextB" in text:
            self._json(answer("B_TEXT"))
            return
        self._json(answer("MOCK_OK"))


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
