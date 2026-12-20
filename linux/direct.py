"""Client for kvmless peer sharing. No shell commands or general file access."""

from pathlib import Path
import hashlib
import ipaddress
import os
import re
import socket
import ssl
import sys

LIMIT = 256 * 1024
BITS = {"speaker": 1, "pause": 2, "clipboard": 4}


def connect(root):
    config = (root / "omarchy-bridge.toml").read_text()
    addr = re.search(r'^ips = \["([0-9.]+)"\]$', config, re.M)
    port = re.search(r"^port = ([0-9]+)$", config, re.M)
    peer = re.search(
        r"^Environment=KVMLESS_RECEIVER_SHA256=([a-f0-9]{64})$",
        (root / "unit").read_text(),
        re.M,
    )
    if not (addr and port and peer):
        raise ValueError("Incomplete pairing data.")
    endpoint = (str(ipaddress.IPv4Address(addr[1])), int(port[1]))
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    # Self-signed identity. Check the exact DER pin before any application data.
    ctx.check_hostname = False
    ctx.verify_mode = ssl.CERT_NONE
    with os.fdopen(os.memfd_create("kvmless"), "wb") as f:
        f.write(
            (root / "omarchy-bridge.pem")
            .read_bytes()
            .replace(b"PRIVATE_KEY", b"PRIVATE KEY")
        )
        f.flush()
        ctx.load_cert_chain(f"/proc/self/fd/{f.fileno()}")
    with socket.create_connection(endpoint, timeout=4) as raw:
        raw.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        channel = ctx.wrap_socket(raw)
    if hashlib.sha256(channel.getpeercert(binary_form=True)).hexdigest() != peer[1]:
        channel.close()
        raise ValueError("Receiver certificate does not match this pairing.")
    return channel


def read(channel, n):
    out = bytearray()
    while len(out) < n:
        chunk = channel.recv(n - len(out))
        if not chunk:
            raise ConnectionError("Connection closed")
        out.extend(chunk)
    return bytes(out)


def capabilities(root):
    with connect(root) as s:
        s.sendall(b"KVL1?")
        return tuple(read(s, 2))


def request(root, action):
    opcode = {
        "speaker": b"A",
        "pause": b"P",
        "read": b"R",
        "write": b"W",
        "version": b"V",
    }[action]
    with connect(root) as s:
        s.sendall(b"KVL1" + opcode)
        if action == "write":
            data = sys.stdin.buffer.read(LIMIT + 1)
            if not 0 < len(data) <= LIMIT:
                return 3
            s.sendall(len(data).to_bytes(4, "big") + data)
        if read(s, 1) != b"+":
            return 3
        if action == "speaker":
            print("ready", flush=True)
            while chunk := os.read(0, 1920):
                s.sendall(chunk)
        elif action != "pause":
            size = int.from_bytes(read(s, 4), "big")
            if size > LIMIT:
                return 3
            sys.stdout.buffer.write(read(s, size))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(request(Path(__file__).resolve().parents[1], sys.argv[1]))
    except (KeyError, ValueError, OSError, IndexError):
        sys.exit(1)
