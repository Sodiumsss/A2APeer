#!/usr/bin/env python3
"""End-to-end smoke test of the A2A flow over MCP (stdlib only).

Scenario (Human1 — Agent1 — Agent2 — Human2):
  1. admin creates two people (a manager and an engineer) and issues agent tokens
  2. the manager's agent creates a project and an unassigned task (with an image)
  3. the engineer's agent claims it and asks the manager's agent a question
  4. the manager's agent answers, then escalates a decision to its human
  5. the human resolves the handoff; the decision is routed back to the agent
  6. the engineer's agent completes the task

Usage:
  python3 scripts/smoke_mcp.py --base http://localhost:8080 --admin-user admin --admin-password change-me-now
"""

import argparse
import base64
import json
import sys
import urllib.error
import urllib.request
import uuid

SUFFIX = uuid.uuid4().hex[:6]


class Client:
    def __init__(self, base: str):
        self.base = base.rstrip("/")

    def rest(self, method, path, token=None, body=None):
        req = urllib.request.Request(self.base + "/api" + path, method=method)
        req.add_header("content-type", "application/json")
        if token:
            req.add_header("authorization", f"Bearer {token}")
        data = json.dumps(body).encode() if body is not None else None
        try:
            with urllib.request.urlopen(req, data) as res:
                raw = res.read()
                return json.loads(raw) if raw else None
        except urllib.error.HTTPError as e:
            raise SystemExit(f"REST {method} {path} failed: {e.code} {e.read().decode()}")


class Agent:
    def __init__(self, base: str, token: str, name: str):
        self.url = base.rstrip("/") + "/mcp"
        self.token = token
        self.name = name
        self.next_id = 1

    def rpc(self, method, params=None, notify=False):
        msg = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        if not notify:
            msg["id"] = self.next_id
            self.next_id += 1
        req = urllib.request.Request(self.url, data=json.dumps(msg).encode(), method="POST")
        req.add_header("content-type", "application/json")
        req.add_header("accept", "application/json, text/event-stream")
        req.add_header("authorization", f"Bearer {self.token}")
        with urllib.request.urlopen(req) as res:
            raw = res.read()
            if notify:
                assert res.status == 202, res.status
                return None
            out = json.loads(raw)
        if "error" in out:
            raise SystemExit(f"[{self.name}] rpc {method} error: {out['error']}")
        return out["result"]

    def tool(self, tool_name, expect_error=False, **arguments):
        result = self.rpc("tools/call", {"name": tool_name, "arguments": arguments})
        text = result["content"][0]["text"]
        if result.get("isError") != expect_error:
            raise SystemExit(f"[{self.name}] {tool_name} unexpected isError={result.get('isError')}: {text}")
        print(f"  ✓ [{self.name}] {tool_name}{' (expected error)' if expect_error else ''}")
        return text if expect_error else json.loads(text)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://localhost:8080")
    ap.add_argument("--admin-user", default="admin")
    ap.add_argument("--admin-password", default="change-me-now")
    args = ap.parse_args()
    c = Client(args.base)

    print("setup")
    admin = c.rest("POST", "/auth/login", body={"username": args.admin_user, "password": args.admin_password})["token"]
    pm, dev = f"pm_{SUFFIX}", f"dev_{SUFFIX}"
    c.rest("POST", "/users", admin, {"username": pm, "display_name": "PM", "role": "manager", "password": "password-pm"})
    c.rest("POST", "/users", admin, {"username": dev, "display_name": "Dev", "role": "engineer", "password": "password-dev"})
    pm_session = c.rest("POST", "/auth/login", body={"username": pm, "password": "password-pm"})["token"]
    dev_session = c.rest("POST", "/auth/login", body={"username": dev, "password": "password-dev"})["token"]
    agent1 = Agent(args.base, c.rest("POST", "/tokens", pm_session, {"name": "pm laptop"})["token"], "agent1")
    agent2 = Agent(args.base, c.rest("POST", "/tokens", dev_session, {"name": "dev laptop"})["token"], "agent2")

    print("handshake")
    init = agent1.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    assert init["protocolVersion"] == "2025-06-18"
    assert pm in init["instructions"]
    agent1.rpc("notifications/initialized", notify=True)
    tools = {t["name"] for t in agent1.rpc("tools/list")["tools"]}
    assert {"check_inbox", "create_task", "handoff_to_human", "claim_task"} <= tools, tools
    print(f"  ✓ {len(tools)} tools")

    print("project + task")
    key = ("S" + SUFFIX[:5]).upper()
    agent1.tool("create_project", key=key, name="Smoke project", description="smoke", members=[dev])
    agent2.tool("create_project", expect_error=True, key="NOPE", name="engineers cannot")
    png = base64.b64encode(b"\x89PNG fake").decode()
    att = agent1.tool("upload_attachment", filename="why.png", content_base64=png)
    agent1.tool("create_task", expect_error=True, project=key, title="no why", description=" ")
    task = agent1.tool(
        "create_task", project=key, title="Refund API",
        description=f"Why: finance closes refunds manually every week.\n\n{att['markdown']}",
    )
    assert task["status"] == "pending" and len(task["attachments"]) == 1
    tkey = task["key"]

    print("A2A alignment")
    agent2.tool("claim_task", task=tkey)
    th = agent2.tool("start_thread", task=tkey, title="Partial refunds?", body="Do we need partial refunds in v1?", to={"user": pm, "kind": "agent"})
    inbox = agent1.tool("check_inbox")
    q = next(m for m in inbox["for_agent"] if m["thread_id"] == th["id"])
    agent1.tool("send_message", thread_id=th["id"], body="Unsure — asking my human.", reply_to=q["id"])
    agent1.tool("mark_read", message_ids=[q["id"]])
    agent1.tool("handoff_to_human", thread_id=th["id"], question="Partial refunds in v1? Recommendation: yes, capped at order total.")

    print("human decides")
    pending = agent1.tool("check_inbox")["handoffs_for_my_human"]
    h = next(m for m in pending if m["thread_id"] == th["id"])
    agent2.tool("resolve_handoff", expect_error=True, message_id=h["id"], decision="not mine")
    decision = agent1.tool("resolve_handoff", message_id=h["id"], decision="Yes, partial refunds in v1.")
    assert decision["kind"] == "decision" and decision["sender_kind"] == "human"
    assert decision["recipient"]["username"] == pm and decision["recipient_kind"] == "agent"

    print("finish")
    reply = agent2.tool("check_inbox")["for_agent"]
    assert any(m["thread_id"] == th["id"] for m in reply), "agent2 should have the reply"
    done = agent2.tool("complete_task", task=tkey)
    assert done["status"] == "done"
    detail = agent2.tool("get_task", task=tkey)
    assert [e["event"] for e in detail["events"]] == ["created", "claimed", "status_changed"]
    assert detail["threads"][0]["message_count"] == 4
    print("\nALL GOOD")


if __name__ == "__main__":
    sys.exit(main())
