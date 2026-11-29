#!/usr/bin/env python3
"""Mock provider for the reviewer-task E2E.

Planner -> one write task. The reviewer task must receive the evidence ledger
digest, otherwise this mock deliberately fails the run.
"""
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

REPORT = os.environ.get("MOCK_REPORT", "/tmp/mock-review-report.md")

PLAN = {
    "rationale": "write then review",
    "tasks": [
        {
            "title": "WriteReport",
            "description": "write the report file",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "report written",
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
            self._json({"data": [{"id": "mock-review"}]})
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
        if "Your task: WriteReport" in text:
            if has_tool_result:
                self._json(answer("WRITE_OK"))
            else:
                content = "# Rapport revu\n\n- fichier écrit par un outil réel\n"
                self._json(tool_call("fs__write", {"path": REPORT, "content": content}))
            return
        if "Your task: Review evidence" in text:
            # The reviewer only counts as independent when it receives proofs.
            if "Evidence ledger digest" not in text or "sha256=" not in text:
                self._json({"error": "reviewer prompt has no evidence digest"}, 500)
                return
            self._json(answer('REVIEW_PASS: {"verdict":"pass","reasons":["file hash present"]}'))
            return
        self._json(answer("MOCK_OK"))


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
