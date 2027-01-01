"""Stands in for GitHub in test-update.ps1: the latest release's description and its installer, over https on this PC.

usage: test-update-server.py <certificate.pem> <installer> <version>

What it serves is in mode.txt, read at each request: `ok`, `damaged` (one byte changed), `cut` (the line drops halfway).
Every request goes to server.log.
"""
import hashlib, http.server, json, pathlib, ssl, sys

cert, setup, version = sys.argv[1:]
data = pathlib.Path(setup).read_bytes()
name = f"Airybar_{version}_x64-setup.exe"
API = "/repos/z1506007392-ops/Airybar/releases/latest"
FILE = f"/z1506007392-ops/Airybar/releases/download/v{version}/{name}"


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        mode = pathlib.Path("mode.txt").read_text().strip()
        with open("server.log", "a") as log:
            print(mode, self.headers["Host"], self.path, file=log)
        if self.path == API:
            asset = {"name": name, "state": "uploaded", "size": len(data), "digest": "sha256:" + hashlib.sha256(data).hexdigest()}
            body = json.dumps({"tag_name": "v" + version, "assets": [asset]}).encode()
        elif self.path == FILE:
            body = data
            if mode == "damaged":
                middle = len(data) // 2
                body = data[:middle] + bytes([data[middle] ^ 1]) + data[middle + 1:]
        else:
            return self.send_error(404)
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body[: len(body) // 2] if mode == "cut" and body is data else body)

    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 443), Handler)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(cert)
server.socket = context.wrap_socket(server.socket, server_side=True)
server.serve_forever()
