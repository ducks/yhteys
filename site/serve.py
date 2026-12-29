"""Static preview with a custom 404 body and no routing fallback."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1] / 'dist/site'


class Static(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        if sys.argv[1] != '0':
            super().log_message(*args)

    def send_error(self, code, message=None, explain=None):
        if code != 404:
            return super().send_error(code, message, explain)
        body = (ROOT / '404.html').read_bytes()
        self.send_response(404)
        self.send_header('Content-Type', 'text/html; charset=utf-8')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        if self.command != 'HEAD':
            self.wfile.write(body)


if __name__ == '__main__':
    handler = partial(Static, directory=str(ROOT))
    with ThreadingHTTPServer(('127.0.0.1', int(sys.argv[1])), handler) as server:
        print(f'http://127.0.0.1:{server.server_port}/', flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
