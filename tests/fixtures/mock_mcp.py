#!/usr/bin/env python3
"""Minimal MCP stdio server used by VEXELYN tests. No network, no side effects."""
import json
import sys

TOOLS = [
    {
        "name": "echo",
        "description": "Echo a text value.",
        "inputSchema": {
            "type": "object",
            "properties": {"text": {"type": "string"}},
            "required": ["text"],
        },
    },
    {
        "name": "sum",
        "description": "Add two integers.",
        "inputSchema": {
            "type": "object",
            "properties": {"a": {"type": "integer"}, "b": {"type": "integer"}},
            "required": ["a", "b"],
        },
    },
]


def send(payload):
    sys.stdout.write(json.dumps(payload) + "\n")
    sys.stdout.flush()


for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    try:
        message = json.loads(line)
    except json.JSONDecodeError:
        continue
    method = message.get("method")
    request_id = message.get("id")
    if request_id is None:
        continue
    if method == "initialize":
        send({"jsonrpc": "2.0", "id": request_id, "result": {
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {}, "resources": {}, "prompts": {}},
            "serverInfo": {"name": "vexelyn-mock", "version": "0.0.0"},
        }})
    elif method == "tools/list":
        send({"jsonrpc": "2.0", "id": request_id, "result": {"tools": TOOLS}})
    elif method == "resources/list":
        send({"jsonrpc": "2.0", "id": request_id, "result": {"resources": [
            {"uri": "mock://note", "name": "note", "description": "Note de test", "mimeType": "text/plain"}
        ]}})
    elif method == "resources/read":
        params = message.get("params", {})
        uri = params.get("uri", "")
        send({"jsonrpc": "2.0", "id": request_id, "result": {"contents": [
            {"uri": uri, "mimeType": "text/plain", "text": "contenu de " + str(uri)}
        ]}})
    elif method == "prompts/get":
        params = message.get("params", {})
        name = params.get("name", "")
        send({"jsonrpc": "2.0", "id": request_id, "result": {
            "description": "Prompt " + str(name),
            "messages": [{"role": "user", "content": {"type": "text", "text": "Résume " + str(params.get("arguments", {}).get("text", ""))}}],
        }})
    elif method == "prompts/list":
        send({"jsonrpc": "2.0", "id": request_id, "result": {"prompts": [
            {"name": "summarize", "description": "Résume un texte", "arguments": [{"name": "text", "required": True}]}
        ]}})
    elif method == "tools/call":
        params = message.get("params", {})
        name = params.get("name")
        args = params.get("arguments", {})
        if name == "echo":
            result = {"content": [{"type": "text", "text": str(args.get("text", ""))}]}
            send({"jsonrpc": "2.0", "id": request_id, "result": result})
        elif name == "sum":
            result = {"content": [{"type": "text", "text": str(int(args.get("a", 0)) + int(args.get("b", 0)))}]}
            send({"jsonrpc": "2.0", "id": request_id, "result": result})
        else:
            send({"jsonrpc": "2.0", "id": request_id, "error": {"code": -32601, "message": "unknown tool"}})
    else:
        send({"jsonrpc": "2.0", "id": request_id, "error": {"code": -32601, "message": "method not found"}})
