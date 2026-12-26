# SPDX-License-Identifier: GPL-3.0-or-later
# made-up-release.py <port> <folder>: serves the files of a made-up release on this computer only,
# for tests of what loads them. The first part of the address says what goes wrong with them:
#   /good /slow   nothing (slow: 4 MB a second)
#   /wrong        the sums are those of other files
#   /cut          the line breaks in the middle of the setup
#   /gone         there is nothing
# With `latest.json` in the folder it also answers like the releases API (WUSEL_RELEASES in
# crates/wusel-engine/src/updater.rs).
import http.server
import pathlib
import sys
import time

folder = pathlib.Path(sys.argv[2])


class Answer(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        how, _, name = self.path.strip("/").partition("/")
        if name.endswith("/releases/latest"):
            name = "latest.json"
        file = folder / name
        if how == "gone" or "/" in name or not file.is_file():
            self.send_error(404)
            return
        data = file.read_bytes()
        if how == "wrong" and name == "SHA256SUMS":
            data = b"".join(b"%064x" % 7 + line[64:] for line in data.splitlines(True))
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        if how == "cut" and name.endswith(".exe"):
            data = data[: len(data) // 2]
        try:
            for at in range(0, len(data), 1 << 18):
                self.wfile.write(data[at : at + (1 << 18)])
                if how == "slow":
                    time.sleep(1 / 16)
        except OSError:
            print("        hung up on", self.path, flush=True)
        self.close_connection = True

    def log_message(self, text, *more):
        print("       ", text % more, flush=True)


http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Answer).serve_forever()
