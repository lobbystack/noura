#!/usr/bin/env python3
"""Imitate noura.app, GitHub releases and GitHub's file storage over HTTPS.

noura.app follows apps/website/static/_redirects as Cloudflare Pages does.
GitHub redirects releases/latest to the newest release and then to a storage
address that carries a signature and no file name, as the real one does.

Mounts: /redirects, /tls (cert.pem and key.pem), /releases/<tag>/<asset>, and
/state, which the test changes while this runs:
  latest   the tag of the latest release
  overlay  a folder under /releases whose files replace a release's own
"""

import email.utils
import hashlib
import http.server
import os
import re
import ssl
import urllib.parse

STORAGE = "release-assets.githubusercontent.com"
REPOSITORY = "/lobbystack/noura/releases"
stored = {}


def rules():
    for line in open("/redirects"):
        parts = line.split()
        if not parts or parts[0].startswith("#"):
            continue
        source, target, status = parts
        pattern = re.sub(r"\\\*", "(?P<splat>.*)", re.escape(source))
        pattern = re.sub(r":([A-Za-z]\w*)", r"(?P<\1>[^/]+)", pattern)
        yield re.compile(pattern + r"\Z"), target, int(status)


RULES = list(rules())


def state(name):
    try:
        return open(f"/state/{name}").read().strip()
    except FileNotFoundError:
        return ""


def asset(tag, name):
    for folder in filter(None, (state("overlay"), tag)):
        path = os.path.join("/releases", folder, name)
        if re.fullmatch(r"[\w.-]+", name) and os.path.isfile(path):
            return path
    return None


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def answer(self, status, headers=(), body=b""):
        self.send_response(status)
        for header in headers:
            self.send_header(*header)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def redirect(self, location):
        self.answer(302, [("Location", location), ("Cache-Control", "no-cache")])

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        host = self.headers.get("Host", "").split(":")[0]
        if host == "noura.app":
            for pattern, target, _ in RULES:
                match = pattern.match(self.path)
                if match:
                    for name, value in match.groupdict().items():
                        target = target.replace(f":{name}", value)
                    return self.redirect(target)
        elif host == "github.com":
            latest = f"{REPOSITORY}/latest/download/"
            if self.path.startswith(latest):
                name = self.path[len(latest):]
                return self.redirect(
                    f"https://github.com{REPOSITORY}/download/{state('latest')}/{name}"
                )
            match = re.fullmatch(
                re.escape(REPOSITORY) + r"/download/([^/]+)/([^/]+)", self.path
            )
            path = match and asset(*match.groups())
            if path:
                key = hashlib.sha256(path.encode()).hexdigest()[:32]
                query = urllib.parse.urlencode(
                    {
                        "sp": "r",
                        "sig": hashlib.sha256(key.encode()).hexdigest(),
                        "rscd": f"attachment; filename={match[2]}",
                    }
                )
                address = f"/github-production-release-asset/1/{key}?{query}"
                stored[address] = path
                return self.redirect(f"https://{STORAGE}{address}")
        elif host == STORAGE:
            # Anything but the exact signed address is refused.
            if self.path not in stored:
                return self.answer(403)
            return self.send_file(stored[self.path])
        self.answer(404)

    def send_file(self, path):
        size = os.path.getsize(path)
        first, last, status = 0, size - 1, 200
        modified = int(os.path.getmtime(path))
        etag = f'"{hashlib.sha256(f"{path}{modified}".encode()).hexdigest()[:16]}"'
        headers = [
            ("Content-Type", "application/octet-stream"),
            ("Accept-Ranges", "bytes"),
            ("Last-Modified", self.date_time_string(modified)),
            ("ETag", etag),
        ]
        since = self.headers.get("If-Modified-Since")
        if since and modified <= email.utils.parsedate_to_datetime(since).timestamp():
            return self.answer(304)
        wanted = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        # A client that resumes a file which has changed gets all of it.
        condition = self.headers.get("If-Range")
        if wanted and condition in (None, etag, self.date_time_string(modified)):
            first = int(wanted[1])
            last = min(int(wanted[2] or last), last)
            if first > last:
                return self.answer(416, [("Content-Range", f"bytes */{size}")])
            status = 206
            headers.append(("Content-Range", f"bytes {first}-{last}/{size}"))
        self.send_response(status)
        for header in headers:
            self.send_header(*header)
        self.send_header("Content-Length", str(last - first + 1))
        self.end_headers()
        if self.command == "HEAD":
            return
        with open(path, "rb") as file:
            file.seek(first)
            left = last - first + 1
            while left:
                chunk = file.read(min(left, 1 << 20))
                self.wfile.write(chunk)
                left -= len(chunk)

    def log_message(self, message, *arguments):
        print(self.headers.get("Host") if hasattr(self, "headers") else "", message % arguments, flush=True)


server = http.server.ThreadingHTTPServer(("", 443), Handler)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain("/tls/cert.pem", "/tls/key.pem")
server.socket = context.wrap_socket(
    server.socket, server_side=True, do_handshake_on_connect=False
)
print("Serving.", flush=True)
server.serve_forever()
