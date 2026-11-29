#!/usr/bin/env python3
"""OpenAI-compatible mock for the central Phase S mission scenario.

Planner request -> deterministic 3-task plan.
Each task request -> one tool call, then a final answer after the tool result.

Environment:
  MOCK_CARGO   absolute path of the real cargo binary to run
  MOCK_REPORT  absolute path of the report file to write
"""
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

CARGO = os.environ.get("MOCK_CARGO", "/usr/bin/cargo")
REPORT = os.environ.get("MOCK_REPORT", "/tmp/mock-report.md")

PLAN = {
    "rationale": "Inspect, test, then report.",
    "tasks": [
        {
            "title": "Inspect",
            "description": "read the git state of the project",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "git summary",
            "idempotent": True,
            "priority": "normal",
        },
        {
            "title": "Test",
            "description": "run the project test suite",
            "agent_index": 0,
            "depends_on": [0],
            "expected_output": "test result",
            "idempotent": True,
            "priority": "high",
        },
        {
            "title": "Report",
            "description": "write the mission report file",
            "agent_index": 0,
            "depends_on": [1],
            "expected_output": "report path",
            "idempotent": False,
            "priority": "high",
        },
    ],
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


def answer(text):
    return {
        "choices": [
            {
                "message": {"role": "assistant", "content": text},
                "finish_reason": "stop",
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
            self._json({"data": [{"id": "mock-mission"}]})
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
        if "Your task: Inspect" in text:
            if has_tool_result:
                self._json(answer("INSPECT_OK: état Git lu"))
            else:
                self._json(tool_call("git__status", {}))
            return
        if "Your task: Test" in text:
            if has_tool_result:
                self._json(answer("TESTS_FAIL: la suite échoue (assertion sur add)"))
            else:
                self._json(tool_call("shell__exec", {"program": CARGO, "args": ["test", "--quiet"]}))
            return
        if "Your task: Report" in text:
            if has_tool_result:
                self._json(answer("RAPPORT_OK: rapport écrit"))
            else:
                content = (
                    "# Rapport de mission\n\n"
                    "- état Git inspecté\n"
                    "- suite de tests exécutée : échec détecté\n"
                    "- correction proposée : add(1, 1) doit renvoyer 2\n"
                )
                self._json(tool_call("fs__write", {"path": REPORT, "content": content}))
            return
        self._json(answer("MOCK_MISSION_OK"))


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
