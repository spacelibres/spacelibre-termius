"""Receive signed GitHub release events. Never run a command from an event."""
import hashlib
import hmac
import json
import os
import re
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

STATE = Path("/var/lib/slssh-release")
REPO = "spacelibres/spacelibre-termius"


def verify(secret, raw, signature, event):
    expected = "sha256=" + hmac.new(secret, raw, hashlib.sha256).hexdigest()
    if not secret or not hmac.compare_digest(expected, signature):
        raise ValueError("signature")
    body = json.loads(raw)
    if body["repository"]["full_name"] != REPO:
        raise ValueError("repository")
    if event == "ping":
        return None
    if event != "release" or body["action"] != "published":
        return None
    release = body["release"]
    if release["draft"] is not False or release["prerelease"] is not False:
        return None
    tag = release["tag_name"]
    if not re.fullmatch(r"v0\.0\.[1-9][0-9]{0,8}", tag):
        raise ValueError("tag")
    return int(tag[5:])


def record(folder, patch):
    last = folder / "published"
    if last.exists() and int(last.read_text()) >= patch:
        return False
    temp = folder / ".new"
    temp.write_text(str(patch))
    temp.replace(last)
    return True


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/hooks/github":
            return self.send_error(404)
        try:
            length = int(self.headers["Content-Length"])
            if not 0 < length <= 1048576 or self.headers.get("Transfer-Encoding"):
                raise ValueError("size")
            patch = verify(self.server.secret, self.rfile.read(length),
                           self.headers.get("X-Hub-Signature-256", ""),
                           self.headers.get("X-GitHub-Event", ""))
        except (ValueError, TypeError, KeyError, RecursionError):
            return self.send_error(403)
        if patch and record(STATE, patch):
            print(f"Accepted signed GitHub release v0.0.{patch}", flush=True)
        self.send_response(202)
        self.end_headers()

    def setup(self):
        self.request.settimeout(6)
        super().setup()


if __name__ == "__main__":
    server = HTTPServer(("127.0.0.1", 18788), Handler)
    server.secret = (Path(os.environ["CREDENTIALS_DIRECTORY"]) / "hook").read_bytes().strip()
    if len(server.secret) < 32:
        raise SystemExit("Missing webhook secret")
    server.serve_forever()
