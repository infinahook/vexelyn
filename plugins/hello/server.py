#!/usr/bin/env python3
"""Example VEXELYN plugin: a deterministic MCP stdio server."""
import json
import os
import sys

TOOLS = [{
    "name": "echo",
    "description": "Echo the provided text.",
    "inputSchema": {
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
    },
}, {
    "name": "env",
    "description": "Return whether a test environment variable is visible.",
    "inputSchema": {"type": "object", "properties": {}},
}]


def send(payload):
    sys.stdout.write(json.dumps(payload) + "\n")
    sys.stdout.flush()


for line in sys.stdin:
    try:
        message = json.loads(line)
    except json.JSONDecodeError:
        continue
    request_id = message.get("id")
    if request_id is None:
        continue
    method = message.get("method")
    if method == "initialize":
        send({"jsonrpc": "2.0", "id": request_id, "result": {
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "hello", "version": "0.1.0"},
        }})
    elif method == "tools/list":
        send({"jsonrpc": "2.0", "id": request_id, "result": {"tools": TOOLS}})
    elif method == "tools/call":
        args = message.get("params", {}).get("arguments", {})
        if message.get("params", {}).get("name") == "env":
            value = os.environ.get("SYNTARA_TEST_SECRET", "absent")
            send({"jsonrpc": "2.0", "id": request_id, "result": {
                "content": [{"type": "text", "text": value}]
            }})
        else:
            send({"jsonrpc": "2.0", "id": request_id, "result": {
                "content": [{"type": "text", "text": str(args.get("text", ""))}]
            }})
    else:
        send({"jsonrpc": "2.0", "id": request_id, "error": {"code": -32601, "message": "unknown method"}})
