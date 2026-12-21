"""Offline checks for the signed deployment notification and replay guard."""
from pathlib import Path
import hmac
import json
import sys
import tempfile
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "deploy"))
from webhook import verify, record, REPO
from serve import version

secret = b"fixture only"
event = {"action": "published", "repository": {"full_name": REPO},
         "release": {"tag_name": "v0.0.42", "draft": False, "prerelease": False}}


def submit(body, signature=None):
    raw = json.dumps(body).encode()
    return verify(secret, raw, signature or "sha256=" + hmac.digest(secret, raw, "sha256").hex(), "release")


assert submit(event) == version("0.0.42") == 42
for body, signature in [(event, "sha256=invalid"), (dict(event, repository={"full_name":"other"}), None),
                        (dict(event, release=dict(event["release"], tag_name="v0.0.42?")), None)]:
    try:
        submit(body, signature)
        raise AssertionError("invalid notification accepted")
    except ValueError:
        pass
assert submit(dict(event, release=dict(event["release"], prerelease=True))) is None
assert submit(dict(event, action="edited")) is None
with tempfile.TemporaryDirectory() as temp:
    for patch, expected in [(42, True), (42, False), (41, False), (43, True)]:
        assert record(Path(temp), patch) == expected
print("Webhook signature, release identity, stale versions and replay rejection passed")
