"""Single-user, authenticated-at-nginx media transfer service. Linux only."""
import contextlib
import http.server
import json
import os
from pathlib import Path
import secrets
import stat
import threading
from urllib.parse import parse_qs, quote, urlsplit

ROOT = Path("/workspace/deas/environment")
STATIC = Path(__file__).resolve().parent
LIMIT = 2 * 1024**3
RESERVE = 1024**3
CHUNK = 1024**2
MEDIA = {".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".tiff", ".mp4",
         ".webm", ".mov", ".mkv", ".avi", ".wav", ".mp3", ".flac", ".ogg", ".m4a"}
DIR_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC


class Rejected(Exception):
    def __init__(self, status, message):
        super().__init__(message)
        self.status = status


def components(path):
    parts = path.split("/")
    if len(parts) > 9 or any(
        not p or p.startswith(".") or len(p.encode("utf-8")) > 240
        or "\\" in p or any(ord(c) < 32 or ord(c) == 127 for c in p)
        for p in parts
    ):
        raise Rejected(400, "Invalid relative media path")
    return parts


def media_name(name):
    parts = components(name)
    if len(parts) != 1 or Path(name).suffix.lower() not in MEDIA:
        raise Rejected(400, "Unsupported media filename")
    return name


@contextlib.contextmanager
def directory(path):
    # Walk all ancestors using descriptors, never follow a symlink.
    fd = os.open("/", DIR_FLAGS)
    try:
        for part in path.parts[1:]:
            nxt = os.open(part, DIR_FLAGS, dir_fd=fd)
            os.close(fd)
            fd = nxt
        info = os.fstat(fd)
        if info.st_uid != os.geteuid() or info.st_mode & 0o022:
            raise Rejected(409, "Media directory has untrusted permissions")
        yield fd
    finally:
        os.close(fd)


def open_regular(fd, name):
    file = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=fd)
    info = os.fstat(file)
    if not stat.S_ISREG(info.st_mode) or info.st_uid != os.geteuid() or info.st_nlink != 1 or info.st_mode & 0o022:
        os.close(file)
        raise Rejected(409, "Not an owned regular media file")
    return file, info


@contextlib.contextmanager
def media_root(kind):
    if kind not in ("input", "output"):
        raise Rejected(400, "Unknown media directory")
    try:
        with directory(ROOT) as root_fd:
            try:
                file, info = open_regular(root_fd, "deas-settings.json")
            except FileNotFoundError:
                settings = {}
            else:
                with os.fdopen(file, "rb") as stream:
                    if info.st_size > 65536:
                        raise Rejected(409, "Settings too large")
                    settings = json.loads(stream.read(65537))
            if not isinstance(settings, dict) or settings.get(kind) not in (None, str(ROOT / "ComfyUI" / kind)):
                raise Rejected(409, "File portal supports only default managed media folders")
        with directory(ROOT / "ComfyUI" / kind) as fd:
            yield fd
    except (OSError, ValueError) as error:
        raise Rejected(409, "Default managed media folder unavailable") from error


def list_media(fd):
    results = []
    visited = 0
    truncated = False

    def walk(current, prefix, depth):
        nonlocal visited, truncated
        with os.scandir(current) as entries:
            for entry in entries:
                visited += 1
                if visited > 5000 or len(results) >= 1000:
                    truncated = True
                    return
                try:
                    components(entry.name)
                    info = entry.stat(follow_symlinks=False)
                    if info.st_uid != os.geteuid() or info.st_mode & 0o022:
                        continue
                    name = prefix + entry.name
                    if stat.S_ISDIR(info.st_mode) and depth < 8:
                        child = os.open(entry.name, DIR_FLAGS, dir_fd=current)
                        try:
                            walk(child, name + "/", depth + 1)
                        finally:
                            os.close(child)
                    elif stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and Path(entry.name).suffix.lower() in MEDIA:
                        results.append({"path": name, "bytes": info.st_size})
                except (OSError, Rejected):
                    continue
                if truncated:
                    return
    walk(fd, "", 0)
    return {"files": sorted(results, key=lambda item: item["path"]), "truncated": truncated}


def capacity(fd, needed):
    v = os.fstatvfs(fd)
    if v.f_bavail * v.f_frsize < needed + RESERVE:
        raise Rejected(507, "Insufficient free disk space")


def upload(fd, name, source, length):
    media_name(name)
    if length <= 0 or length > LIMIT:
        raise Rejected(413, "Upload must be between 1 byte and 2 GiB")
    capacity(fd, length)
    temp = ".deas-upload-" + secrets.token_hex(16)
    handle = os.open(temp, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600, dir_fd=fd)
    try:
        with os.fdopen(handle, "wb") as stream:
            remaining = length
            while remaining:
                data = source.read(min(remaining, CHUNK))
                if not data:
                    raise Rejected(400, "Incomplete upload")
                capacity(fd, len(data))
                stream.write(data)
                remaining -= len(data)
            stream.flush()
            os.fsync(stream.fileno())
        try:
            # Exclusive publication; never replace any existing file or symlink.
            os.link(temp, name, src_dir_fd=fd, dst_dir_fd=fd, follow_symlinks=False)
        except FileExistsError as error:
            raise Rejected(409, "Filename already exists; choose another name") from error
    finally:
        os.unlink(temp, dir_fd=fd)


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"
    server_version = "DEASFilePortal"
    sys_version = ""

    def setup(self):
        super().setup()
        self.connection.settimeout(30)

    def log_message(self, *_args):
        pass  # Never log media filenames or request headers.

    def reply(self, status, body, mime="application/json"):
        self.send_response(status)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    def json(self, status, value):
        self.reply(status, json.dumps(value, ensure_ascii=True).encode())

    def request_route(self):
        route = urlsplit(self.path)
        query = parse_qs(route.query, strict_parsing=True, max_num_fields=2)
        return route.path, query

    def do_GET(self):
        try:
            route, query = self.request_route()
            if route in ("/files/", "/files/app.js") and not query:
                file = "file_portal.html" if route.endswith("/") else "file_portal.js"
                self.reply(200, (STATIC / file).read_bytes(),
                           "text/html; charset=utf-8" if route.endswith("/") else "text/javascript; charset=utf-8")
            elif route == "/files/api/list" and not query:
                with media_root("output") as fd:
                    self.json(200, list_media(fd))
            elif route == "/files/api/download" and set(query) == {"path"} and len(query["path"]) == 1:
                self.download(query["path"][0])
            else:
                self.json(404, {"error": "Unknown file portal route"})
        except Rejected as error:
            self.json(error.status, {"error": str(error)})
        except (OSError, ValueError):
            self.json(400, {"error": "Media request unavailable"})

    def download(self, path):
        parts = components(path)
        media_name(parts[-1])
        with media_root("output") as root:
            fd = os.dup(root)
            try:
                for part in parts[:-1]:
                    child = os.open(part, DIR_FLAGS, dir_fd=fd)
                    os.close(fd)
                    fd = child
                    info = os.fstat(fd)
                    if info.st_uid != os.geteuid() or info.st_mode & 0o022:
                        raise Rejected(409, "Untrusted media subdirectory")
                handle, info = open_regular(fd, parts[-1])
                with os.fdopen(handle, "rb") as stream:
                    self.send_response(200)
                    self.send_header("Content-Type", "application/octet-stream")
                    self.send_header("Content-Disposition", "attachment; filename*=UTF-8''" + quote(parts[-1], safe=""))
                    self.send_header("Content-Length", str(info.st_size))
                    self.send_header("Cache-Control", "no-store")
                    self.end_headers()
                    remaining = info.st_size
                    try:
                        while remaining:
                            data = stream.read(min(CHUNK, remaining))
                            if not data:
                                break
                            self.wfile.write(data)
                            remaining -= len(data)
                    except OSError:
                        self.close_connection = True
            finally:
                os.close(fd)

    def do_POST(self):
        try:
            # Nginx overwrites this internal header only after the exact Origin check.
            if self.headers.get("X-DEAS-Upload-Allowed") != "1":
                raise Rejected(403, "Upload origin not authorized")
            route, query = self.request_route()
            if route != "/files/api/upload" or set(query) != {"name"} or len(query["name"]) != 1:
                raise Rejected(404, "Unknown upload route")
            lengths = self.headers.get_all("Content-Length") or []
            if self.headers.get("Transfer-Encoding") or len(lengths) != 1 or not lengths[0].isdigit():
                raise Rejected(411, "Exact Content-Length required")
            if self.headers.get("Content-Type") != "application/octet-stream":
                raise Rejected(415, "Binary upload required")
            with media_root("input") as fd:
                upload(fd, query["name"][0], self.rfile, int(lengths[0]))
            self.json(201, {"ok": True})
        except Rejected as error:
            self.json(error.status, {"error": str(error)})
        except (OSError, ValueError):
            self.json(400, {"error": "Upload failed; no completed file was published"})


class Server(http.server.ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True
    request_queue_size = 8
    slots = threading.BoundedSemaphore(4)

    def process_request(self, request, address):
        if not self.slots.acquire(blocking=False):
            self.shutdown_request(request)
            return
        try:
            super().process_request(request, address)
        except BaseException:
            self.slots.release()
            raise

    def process_request_thread(self, request, address):
        try:
            super().process_request_thread(request, address)
        finally:
            self.slots.release()


if __name__ == "__main__":
    os.umask(0o077)
    Server(("127.0.0.1", 6081), Handler).serve_forever()
