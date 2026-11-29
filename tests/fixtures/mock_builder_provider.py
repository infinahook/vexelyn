#!/usr/bin/env python3
"""Mock provider for the App Builder: returns a manifest only for Notes API docs."""
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

MANIFEST = {
    "name": "Notes API",
    "description": "Généré depuis la documentation",
    "base_url": "http://127.0.0.1:9",
    "auth_kind": "none",
    "capabilities": [
        {"id": "list_notes", "method": "GET", "path": "/notes", "description": "Lister"},
        {"id": "create_note", "method": "POST", "path": "/notes", "description": "Créer"},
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
            self._json({"data": [{"id": "mock-builder"}]})
            return
        self._json({"error": "not found"}, 404)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        request = json.loads(self.rfile.read(length) or b"{}")
        messages = request.get("messages", [])
        text = "\n".join(str(message.get("content", "")) for message in messages)
        if "VEXELYN App Builder" in text:
            if "Notes API" in text:
                self._json(answer("```json\n" + json.dumps(MANIFEST) + "\n```"))
            else:
                self._json(answer("Je ne peux pas produire de manifeste exploitable."))
            return
        self._json(answer("MOCK_OK"))


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler)
    server.serve_forever()
