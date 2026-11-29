#!/usr/bin/env python3
"""Mock provider for the autonomous intelligence E2E.

Planner -> 2-task plan. Task "First" fails once at the provider boundary
(HTTP 500), then succeeds with a real shell tool call. Task "Report" writes a
real file. This makes the bounded-repair path deterministic.
"""
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

REPORT = os.environ.get("MOCK_REPORT", "/tmp/mock-intelligence-report.md")

PLAN = {
    "rationale": "run then report",
    "tasks": [
        {
            "title": "First",
            "description": "run a real command",
            "agent_index": 0,
            "depends_on": [],
            "expected_output": "first result",
            "idempotent": True,
            "priority": "normal",
        },
        {
            "title": "Report",
            "description": "write the report file",
            "agent_index": 0,
            "depends_on": [0],
            "expected_output": "report path",
            "idempotent": False,
            "priority": "high",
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
            self._json({"data": [{"id": "mock-repair"}]})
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
        if "Your task: First" in text:
            if "[repair]" not in text:
                # Deliberate transient failure: the first attempt never reaches
                # a tool, so the mission must repair before it can succeed.
                self._json({"error": "transient provider failure"}, 500)
                return
            if has_tool_result:
                self._json(answer("FIRST_OK"))
            else:
                self._json(tool_call("shell__exec", {"program": "/usr/bin/true"}))
            return
        if "Your task: Report" in text:
            if has_tool_result:
                self._json(answer("REPORT_OK"))
            else:
                content = "# Rapport d'intelligence\n\n- commande réelle exécutée\n- réparation bornée appliquée\n- résultat vérifié par preuves\n"
                self._json(tool_call("fs__write", {"path": REPORT, "content": content}))
            return
        self._json(answer("MOCK_OK"))


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
