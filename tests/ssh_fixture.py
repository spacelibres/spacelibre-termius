"""Disposable loopback-only SSH/SFTP server for the Rust integration test."""
import os
import posixpath
import logging
import secrets
import socket
import sys
import subprocess
import threading
import time
from pathlib import Path
import paramiko as ssh

# Client disconnects are intentional during the unknown-host rejection test.
logging.getLogger("paramiko.transport").setLevel(logging.CRITICAL)

base = Path(sys.argv[1]).resolve()
root = base / "remote"
root.mkdir()
if sys.argv[2:3] == ["auth"]:
    import io
    from cryptography.hazmat.primitives import serialization as ser
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    def ed_key():
        key_data = Ed25519PrivateKey.generate().private_bytes(
            ser.Encoding.PEM, ser.PrivateFormat.OpenSSH, ser.NoEncryption())
        return ssh.Ed25519Key.from_private_key(io.StringIO(key_data.decode("ascii")))

    host = ed_key()
    replaced = ed_key()
else:
    host = ssh.RSAKey.generate(2048)
password = secrets.token_urlsafe()
user = ssh.RSAKey.generate(2048)
key = base / "identity"
key.touch()
if os.name == "nt":
    owner = subprocess.check_output(["whoami"], text=True).strip()
    subprocess.run(["icacls", str(key), "/inheritance:r", "/grant:r", owner + ":F"],
                   stdout=subprocess.DEVNULL, check=True)
else:
    key.chmod(0o600)
user.write_private_key_file(str(key))


class Server(ssh.ServerInterface):
    def check_auth_password(self, username, supplied):
        if username == "test" and supplied == password:
            return ssh.AUTH_SUCCESSFUL
        return ssh.AUTH_FAILED

    def check_auth_publickey(self, username, key):
        if username == "test" and key == user:
            return ssh.AUTH_SUCCESSFUL
        return ssh.AUTH_FAILED

    def get_allowed_auths(self, username):
        return "publickey,password"

    def check_channel_request(self, kind, chanid):
        if kind == "session":
            return ssh.OPEN_SUCCEEDED
        return ssh.OPEN_FAILED_ADMINISTRATIVELY_PROHIBITED

    def check_channel_pty_request(self, *args):
        return True

    def check_channel_shell_request(self, channel):
        if sys.argv[2:3] != ["auth"]:
            return False

        def reply():
            channel.sendall(b"loopback shell ready\r\n")
            channel.settimeout(60)
            incoming = b""
            while len(incoming) < 64:
                data = channel.recv(64)
                if not data:
                    return
                incoming += data
                if b"check" in incoming:
                    channel.sendall(b"browser SSH OK\r\n")
                    incoming = b""
        threading.Thread(target=reply, daemon=True).start()
        return True

    def check_channel_exec_request(self, channel, command):
        # A fixed echo only. Never execute anything sent over the network.
        def echo():
            channel.sendall(b"loopback ready\r\n")
            channel.send_exit_status(0)
            channel.close()
        threading.Timer(0.1, echo).start()
        return True


def path(name):
    p = (root / name.lstrip("/")).resolve()
    if not p.is_relative_to(root):
        raise PermissionError()
    return p


class SlowPeerRead(ssh.SFTPHandle):
    def close(self):
        # Hold a read handle briefly so Windows rejects premature deletion.
        time.sleep(0.2)
        super().close()


class Files(ssh.SFTPServerInterface):
    # Windows does not store POSIX mode bits. Keep them in the test server's
    # session so SETSTAT and READDIR round-trip over the actual SFTP channel.
    def __init__(self, server):
        super().__init__(server)
        self.modes = {}

    def canonicalize(self, name):
        # The virtual root is POSIX, regardless of the Windows Python version.
        return posixpath.normpath("/" + name.lstrip("/"))

    def attributes(self, file):
        attrs = ssh.SFTPAttributes.from_stat(file.stat(), file.name)
        if file in self.modes:
            attrs.st_mode = (attrs.st_mode & ~0o777) | self.modes[file]
        return attrs

    def chattr(self, name, attr):
        target = path(name)
        if not target.exists():
            return ssh.SFTP_NO_SUCH_FILE
        if attr.st_mode is None or attr.st_mode & ~0o777:
            return ssh.SFTP_FAILURE
        self.modes[target] = attr.st_mode
        return ssh.SFTP_OK

    def list_folder(self, name):
        return [self.attributes(f) for f in path(name).iterdir()]

    def stat(self, name):
        try:
            return self.attributes(path(name))
        except OSError:
            return ssh.SFTP_NO_SUCH_FILE

    lstat = stat

    def open(self, name, flags, attr):
        if name.endswith("/nested/a") and (root / ".deny-read").exists():
            return ssh.SFTP_PERMISSION_DENIED
        marker = root / ".simulate-edit"
        if name.endswith(".tmp") and marker.exists():
            marker.unlink()
            (root / "sample.txt").write_bytes(b"other editor")
        try:
            fd = os.open(path(name), flags | os.O_BINARY, 0o600)
        except OSError:
            return ssh.SFTP_FAILURE
        peer_read = path(name).parent == root / "other" and not flags & (os.O_RDWR | os.O_WRONLY)
        handle = SlowPeerRead(flags) if peer_read else ssh.SFTPHandle(flags)
        if flags & os.O_RDWR:
            handle.readfile = handle.writefile = os.fdopen(fd, "r+b", buffering=0)
        elif flags & os.O_WRONLY:
            handle.writefile = os.fdopen(fd, "wb")
        else:
            handle.readfile = os.fdopen(fd, "rb")
        return handle

    def mkdir(self, name, attr):
        path(name).mkdir()
        return ssh.SFTP_OK

    def rmdir(self, name):
        path(name).rmdir()
        return ssh.SFTP_OK

    def remove(self, name):
        path(name).unlink()
        return ssh.SFTP_OK

    def rename(self, src, dst):
        path(src).rename(path(dst))
        return ssh.SFTP_OK

    def posix_rename(self, src, dst):
        path(src).replace(path(dst))
        return ssh.SFTP_OK


class ExtendedSFTP(ssh.SFTPServer):
    # Paramiko handles POSIX rename but does not advertise the extension.
    def _send_server_version(self):
        kind, payload = self._read_packet()
        assert kind == ssh.sftp.CMD_INIT
        reply = ssh.Message()
        reply.add_int(3)
        reply.add_string("posix-rename@openssh.com")
        reply.add_string("1")
        self._send_packet(ssh.sftp.CMD_VERSION, reply)
        return int.from_bytes(payload[:4], "big")


class ForwardServer(Server):
    """Only for the loopback transfer test. Allow exactly one target and message."""
    def __init__(self, transport):
        self.transport = transport
        self.target = ("127.0.0.1", int(sys.argv[3]))
        self.binding = ("127.0.0.1", int(sys.argv[4]))

    @staticmethod
    def expect(stream, message):
        value = b""
        while len(value) < len(message):
            part = stream.recv(len(message) - len(value))
            if not part:
                raise EOFError()
            value += part
        if value != message:
            raise ValueError("unexpected test message")

    def exchange(self, incoming, outgoing):
        incoming.settimeout(8)
        outgoing.settimeout(8)
        self.expect(incoming, b"ping")
        outgoing.sendall(b"ping")
        self.expect(outgoing, b"pong")
        incoming.sendall(b"pong")

    def check_channel_direct_tcpip_request(self, chanid, origin, destination):
        if destination == self.target:
            return ssh.OPEN_SUCCEEDED
        return ssh.OPEN_FAILED_ADMINISTRATIVELY_PROHIBITED

    def direct(self, channel):
        with socket.create_connection(self.target, timeout=8) as endpoint:
            self.exchange(channel, endpoint)

    def check_port_forward_request(self, address, port):
        if (address, port) != self.binding:
            return False
        listener = socket.socket()
        listener.settimeout(10)
        listener.bind(self.binding)
        listener.listen(1)

        def one_request():
            with listener:
                client, origin = listener.accept()
                with client:
                    with self.transport.open_forwarded_tcpip_channel(origin, self.binding) as channel:
                        self.exchange(client, channel)

        threading.Thread(target=one_request, daemon=True).start()
        return port


def serve(client):
    with ssh.Transport(client) as transport:
        transport.add_server_key(host)
        transport.set_subsystem_handler("sftp", ExtendedSFTP, Files)
        try:
            forwarding = sys.argv[2:3] == ["forward"]
            handler = ForwardServer(transport) if forwarding else Server()
            transport.start_server(server=handler)
        except (EOFError, ConnectionResetError, ssh.SSHException):
            return
        channel = transport.accept(10)
        if channel:
            if forwarding:
                handler.direct(channel)
            transport.join(180)


with socket.socket() as listener:
    listener.bind(("127.0.0.1", 0))
    listener.listen()
    listener.settimeout(180 if os.environ.get("CI") else 60)
    port = listener.getsockname()[1]
    (base / "known").write_text(f"[127.0.0.1]:{port} {host.get_name()} {host.get_base64()}\n")
    if sys.argv[2:3] == ["auth"]:
        (base / "changed").write_text(f"[127.0.0.1]:{port} {replaced.get_name()} {replaced.get_base64()}\n")
    print(port, flush=True)
    if sys.argv[2:3] == ["auth"]:
        print(password, flush=True)
    while True:
        client, _ = listener.accept()
        threading.Thread(target=serve, args=(client,), daemon=True).start()
