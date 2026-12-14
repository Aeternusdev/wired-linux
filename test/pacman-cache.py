#!/usr/bin/env python3
import email.utils
import os
import shutil
import sys
import threading
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

UPSTREAM = sys.argv[1].rstrip("/")
ROOT = Path(sys.argv[2]).resolve()
STATS = {"disk": 0, "fetched": 0, "bytes": 0, "revalidated": 0}
LOCK = threading.Lock()


def count(key, n=1):
    with LOCK:
        STATS[key] += n


# A local cache in front of an Arch mirror, for test/run.sh: packages (name-ver-rel-arch
# .pkg.tar.zst and their .sig) are kept by name and never fetched twice; the databases (.db,
# .files) are revalidated with the mirror on every request.


def is_package(name):
    return ".pkg.tar." in name


def stem(name):
    return name.split(".pkg.tar.")[0]


def pkgname(name):
    return stem(name).rsplit("-", 3)[0]


def prune(path):
    keep = pkgname(path.name)
    for old in path.parent.glob(f"{keep}-*.pkg.tar.*"):
        if pkgname(old.name) == keep and stem(old.name) != stem(path.name):
            old.unlink(missing_ok=True)


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        sys.stderr.write("%s\n" % (fmt % args))

    def target(self):
        rel = self.path.split("?", 1)[0].lstrip("/")
        local = (ROOT / rel).resolve()
        if ROOT not in local.parents:
            return rel, None
        return rel, local

    def send_file(self, local, head):
        size = local.stat().st_size
        self.send_response(200)
        self.send_header("Content-Length", str(size))
        self.send_header("Last-Modified", email.utils.formatdate(local.stat().st_mtime, usegmt=True))
        self.end_headers()
        if not head:
            with open(local, "rb") as f:
                shutil.copyfileobj(f, self.wfile, 1 << 20)

    def send_error_code(self, code):
        self.send_response(code)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def fetch(self, rel, local, head):
        req = urllib.request.Request(f"{UPSTREAM}/{rel}", method="HEAD" if head else "GET")
        if local.exists() and not is_package(local.name):
            req.add_header("If-Modified-Since", email.utils.formatdate(local.stat().st_mtime, usegmt=True))
        try:
            resp = urllib.request.urlopen(req, timeout=60)
        except urllib.error.HTTPError as e:
            if e.code == 304:
                count("revalidated")
                return self.send_file(local, head)
            return self.send_error_code(e.code)
        except OSError:
            if local.exists():
                count("disk")
                return self.send_file(local, head)
            return self.send_error_code(502)
        with resp:
            length = resp.headers.get("Content-Length")
            self.send_response(200)
            if length:
                self.send_header("Content-Length", length)
            else:
                self.send_header("Connection", "close")
                self.close_connection = True
            modified = resp.headers.get("Last-Modified")
            if modified:
                self.send_header("Last-Modified", modified)
            self.end_headers()
            if head:
                return
            local.parent.mkdir(parents=True, exist_ok=True)
            tmp = local.with_name(f".{local.name}.{threading.get_ident()}")
            got = 0
            try:
                with open(tmp, "wb") as out:
                    while chunk := resp.read(1 << 20):
                        out.write(chunk)
                        self.wfile.write(chunk)
                        got += len(chunk)
                if length and got != int(length):
                    raise OSError("short read")
                if modified:
                    t = email.utils.parsedate_to_datetime(modified).timestamp()
                    os.utime(tmp, (t, t))
                os.replace(tmp, local)
            except OSError:
                tmp.unlink(missing_ok=True)
                self.close_connection = True
                return
            count("fetched")
            count("bytes", got)
            if is_package(local.name):
                prune(local)

    def serve(self, head):
        rel, local = self.target()
        if local is None or not rel:
            return self.send_error_code(404)
        if is_package(local.name) and local.exists():
            count("disk")
            return self.send_file(local, head)
        self.fetch(rel, local, head)

    def do_GET(self):
        self.serve(False)

    def do_HEAD(self):
        self.serve(True)


def main():
    ROOT.mkdir(parents=True, exist_ok=True)
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.daemon_threads = True
    print(server.server_address[1], flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    import signal

    def stop(*_):
        print(
            f"from disk {STATS['disk']}, unchanged {STATS['revalidated']}, "
            f"downloaded {STATS['fetched']} ({STATS['bytes'] / 1e6:.0f} MB)",
            file=sys.stderr,
            flush=True,
        )
        os._exit(0)

    signal.signal(signal.SIGTERM, stop)
    main()
