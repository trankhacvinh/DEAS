"""CPU smoke: authentication, HTTP and real WebSocket-to-VNC handshake."""
import base64
import http.client
import os
import socket
import struct
import time
import urllib.parse

origin = os.environ.get("DEAS_TEST_ORIGIN", "http://127.0.0.1:8080")
parsed = urllib.parse.urlparse(origin)
host, port = parsed.hostname, parsed.port or 8080
password = os.environ["DEAS_PASSWORD"]
auth = "Basic " + base64.b64encode(("deas:" + password).encode()).decode()


def http_status(path, headers=None):
    conn = http.client.HTTPConnection(host, port, timeout=5)
    try:
        conn.request("GET", path, headers=headers or {})
        response = conn.getresponse()
        return response.status, response.read()
    finally:
        conn.close()


def ws_probe(expected, credential=None, request_origin=origin):
    with socket.create_connection((host, port), timeout=10) as sock:
        sock.settimeout(10)
        key = base64.b64encode(os.urandom(16)).decode()
        headers = [
            "GET /websockify HTTP/1.1", f"Host: {parsed.netloc}",
            "Upgrade: websocket", "Connection: Upgrade",
            "Sec-WebSocket-Version: 13", f"Sec-WebSocket-Key: {key}",
            "Sec-WebSocket-Protocol: binary", f"Origin: {request_origin}",
        ]
        if credential:
            headers.append("Authorization: " + credential)
        sock.sendall(("\r\n".join(headers) + "\r\n\r\n").encode())
        with sock.makefile("rb") as stream:
            status = int(stream.readline().split()[1])
            assert status == expected, f"WebSocket status {status}, expected {expected}"
            while stream.readline() not in (b"\r\n", b""):
                pass
            if expected != 101:
                return
            # Verify the bridge reaches an actual VNC server, not just a 101 response.
            h = stream.read(2)
            assert len(h) == 2 and h[0] & 15 == 2
            n = h[1] & 127
            if n == 126:
                n = struct.unpack("!H", stream.read(2))[0]
            elif n == 127:
                n = struct.unpack("!Q", stream.read(8))[0]
            assert n <= 4096 and stream.read(n).startswith(b"RFB "), "VNC handshake missing"


for _ in range(60):
    try:
        if http_status("/vnc.html")[0] == 401:
            break
    except (OSError, http.client.HTTPException):
        pass
    time.sleep(2)
else:
    raise RuntimeError("authenticated desktop did not become reachable")
assert http_status("/vnc.html", {"Authorization": "Basic Zm9vOmJhcg=="})[0] == 401
status, body = http_status("/vnc.html", {"Authorization": auth})
assert status == 200 and b"noVNC" in body
ws_probe(401)
ws_probe(403, auth, "https://example.invalid")
ws_probe(101, auth)
print("PASS: HTTP authentication, foreign-origin rejection and VNC handshake")

# Exercise the same authenticated public gateway as the desktop.
import json


def media_request(method, path, body=None, headers=None):
    conn = http.client.HTTPConnection(host, port, timeout=10)
    try:
        conn.request(method, path, body=body, headers=headers or {})
        response = conn.getresponse()
        return response.status, response.read()
    finally:
        conn.close()


assert http_status("/files/")[0] == 401
assert http_status("/files/api/list")[0] == 401
headers = {"Authorization": auth}
assert http_status("/files/", headers)[0] == 200
code, result = http_status("/files/api/list", headers)
assert code == 200 and json.loads(result)["files"] == [{"path": "sub/sample.mp4", "bytes": 11}]
assert http_status("/files/api/download?path=sub%2Fsample.mp4", headers) == (200, b"test-output")
assert http_status("/files/api/download?path=..%2F..%2Fetc%2Fpasswd", headers)[0] != 200
assert http_status("/files/api/download?path=secret.png", headers)[0] != 200
binary = {"Content-Type": "application/octet-stream", "Origin": origin}
assert media_request("POST", "/files/api/upload?name=sample.png", b"media", binary)[0] == 401
assert media_request("POST", "/files/api/upload?name=sample.png", b"media", {**binary, **headers, "Origin": "https://example.invalid"})[0] == 403
assert media_request("POST", "/files/api/upload?name=sample.png", b"media", {**binary, **headers})[0] == 201
assert media_request("POST", "/files/api/upload?name=sample.png", b"overwrite", {**binary, **headers})[0] == 409
assert media_request("POST", "/files/api/upload?name=payload.py", b"test", {**binary, **headers})[0] == 400
print("PASS: authenticated file portal, origin restriction, confined paths and exclusive upload")
