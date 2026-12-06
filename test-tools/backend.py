from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import sys
import time

PORT = int(sys.argv[1])

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps({
            "backend": f"backend-{PORT}",
            "path": self.path,
            "timestamp": time.time()
        }).encode()

        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, fmt, *args):
        print(f"[{PORT}] {args[0]}")

server = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
print(f"Backend listening on 127.0.0.1:{PORT}", flush=True)
server.serve_forever()
