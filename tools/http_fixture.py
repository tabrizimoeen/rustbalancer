"""Loopback-only HTTP/1.1 fixture for the Compose example and load tests."""

import argparse
import asyncio


async def serve_connection(reader, writer, body, label, delay_ms=0):
    head = (
        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n"
        + f"Content-Length: {len(body)}\r\nX-Backend: {label}\r\n".encode("ascii")
    )
    try:
        while True:
            raw = await asyncio.wait_for(reader.readuntil(b"\r\n\r\n"), 60)
            lines = raw.lower().split(b"\r\n")
            if not lines[0].startswith(b"get "):
                writer.write(b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                await writer.drain()
                return
            closing = any(line.split(b":", 1)[0] == b"connection" and
                          line.split(b":", 1)[-1].strip() == b"close" for line in lines[1:])
            if delay_ms:
                await asyncio.sleep(delay_ms / 1000)
            writer.write(head + (b"Connection: close\r\n" if closing else b"") + b"\r\n" + body)
            await writer.drain()
            if closing:
                return
    except (ConnectionError, asyncio.IncompleteReadError, asyncio.LimitOverrunError, TimeoutError):
        pass
    finally:
        writer.close()
        try:
            await writer.wait_closed()
        except ConnectionError:
            pass


async def main(ports, payload_bytes, show_label, delay_ms=0):
    servers = []
    try:
        for port in ports:
            label = str(port)
            body = (f"Backend {label}\n".encode("ascii") if show_label else b"x" * payload_bytes)

            async def handler(reader, writer, body=body, label=label):
                await serve_connection(reader, writer, body, label, delay_ms)

            servers.append(await asyncio.start_server(handler, "127.0.0.1", port, limit=16384))
        print("HTTP fixtures ready", *ports, flush=True)
        await asyncio.gather(*(server.serve_forever() for server in servers))
    finally:
        for server in servers:
            server.close()
            await server.wait_closed()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ports", nargs="+", type=int)
    parser.add_argument("--payload-bytes", default=1024, type=int, choices=(1024, 16384, 65536))
    parser.add_argument("--show-label", action="store_true")
    parser.add_argument("--delay-ms", type=int, default=0)
    args = parser.parse_args()
    if not 0 <= args.delay_ms <= 5000:
        parser.error("delay-ms must be in 0..5000")
    try:
        asyncio.run(main(args.ports, args.payload_bytes, args.show_label, args.delay_ms))
    except KeyboardInterrupt:
        pass
