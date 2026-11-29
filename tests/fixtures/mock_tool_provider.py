#!/usr/bin/env python3
"""OpenAI-compatible mock that emits one fs.write tool call, then a final answer.

Used by the terminal/artifact end-to-end test: the agent must really write a
file through the ToolExecutor, be interrupted by an approval, resume, and the
artifact inventory must find that file with its provenance.
"""
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class Handler(BaseHTTPRequestHandler):
    target = os.environ.get("MOCK_TARGET", "/tmp/mock-artifact.txt")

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
            self._json({"data": [{"id": "mock-tool"}]})
            return
        self._json({"error": "not found"}, 404)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        request = json.loads(self.rfile.read(length) or b"{}")
        messages = request.get("messages", [])
        text = "\n".join(str(message.get("content", "")) for message in messages)
        has_tool_result = any(message.get("role") == "tool" for message in messages)
        if "assistant du Terminal VEXELYN" in text:
            message = {
                "role": "assistant",
                "content": "MOCK_ASSISTANT: `ls -la` liste les fichiers avec leurs permissions, tailles et dates, y compris les entrées cachées commençant par un point.",
            }
            finish = "stop"
        elif not has_tool_result:
            arguments = json.dumps(
                {
                    "path": self.target,
                    "content": "# Rapport mock\n\nFichier écrit par un agent réel.\n",
                }
            )
            message = {
                "role": "assistant",
                "content": None,
                "tool_calls": [
                    {
                        "id": "call_mock_1",
                        "type": "function",
                        "function": {"name": "fs__write", "arguments": arguments},
                    }
                ],
            }
            finish = "tool_calls"
        else:
            message = {
                "role": "assistant",
                "content": "Rapport écrit : " + self.target,
            }
            finish = "stop"
        self._json(
            {
                "id": "chatcmpl-mock",
                "object": "chat.completion",
                "created": 0,
                "model": request.get("model", "mock-tool"),
                "choices": [{"index": 0, "message": message, "finish_reason": finish}],
                "usage": {"prompt_tokens": 5, "completion_tokens": 5, "total_tokens": 10},
            }
        )


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
