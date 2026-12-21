"""Keep the web and MCP gateway on the verified Linux update channel."""
from pathlib import Path
import re
import subprocess
import time
import urllib.request

EXE = "/opt/slssh/spacelibre-gateway"
STATE = Path("/var/lib/slssh-release/published")
ARGS = [EXE, "serve", "/var/lib/slssh/accounts", "18787", "https://termius.spacelibre.cn"]


def version(value):
    match = re.fullmatch(r"0\.0\.([0-9]{1,9})", value.strip())
    if not match:
        raise ValueError("Invalid version")
    return int(match[1])


def running():
    with urllib.request.urlopen("http://127.0.0.1:18787/api/v1/version", timeout=5) as res:
        return version(res.read(64).decode())


def idle():
    # Caddy disables upstream keep-alives. Active WebSockets keep their TCP socket.
    return not subprocess.check_output(["ss", "-Htn", "state", "established", "sport", "=", ":18787"], timeout=5).strip()


def desired():
    return int(STATE.read_text()) if STATE.is_file() else 0


def check():
    subprocess.run([EXE, "--check-update"], timeout=1950, check=True)
    return version(subprocess.check_output([EXE, "--version"], timeout=25, text=True))


def main():
    next_check, observed = time.monotonic()+180, 0
    gateway = subprocess.Popen(ARGS)
    wanted = 0
    while gateway.poll() is None:
        time.sleep(6)
        try:
            patch = desired()
            if patch > observed or time.monotonic() >= next_check:
                observed = patch
                next_check = time.monotonic()+120
                wanted = check()
                if wanted >= observed:
                    next_check = time.monotonic()+3600
            if wanted and wanted > running() and idle():
                time.sleep(4)
                if not idle():
                    continue
                print(f"Activating verified gateway 0.0.{wanted}", flush=True)
                gateway.terminate()
                gateway.wait(timeout=20)
                gateway = subprocess.Popen(ARGS)
                time.sleep(4)
                if running() < wanted:
                    raise RuntimeError("Updated gateway did not start")
                wanted = 0
        except (OSError, ValueError, subprocess.SubprocessError) as exc:
            print("Gateway check deferred", type(exc).__name__, flush=True)
    raise SystemExit("Gateway exited")


if __name__ == "__main__":
    main()
