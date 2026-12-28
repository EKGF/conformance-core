"""Runs a worker inside this process, so that a debugger can stop in the product.

The command still asks and judges. It starts a small program, the relay, as its worker. The relay
passes each line on to this process, and back.
"""
from __future__ import annotations

import hmac
import importlib.util
import secrets
import socket
import sys
import threading
import time
from collections.abc import Sequence
from pathlib import Path

from .command import CommandFailed, Judge, Reported
from .worker import Worker

HOST = "127.0.0.1"
LOOK_SECONDS = 0.2
# For the whole token. The relay sends it at once.
TOKEN_SECONDS = 2.0


def load_worker(path: Path) -> type[Worker]:
    """The one worker class of a file."""
    name = f"_conformance_worker_{path.stem}"
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise CommandFailed(f"{path} is not a Python file")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    # As if Python had started the file itself.
    sys.path.insert(0, str(path.parent))
    spec.loader.exec_module(module)
    here = [
        value for value in vars(module).values()
        if isinstance(value, type) and issubclass(value, Worker) and value.__module__ == name
    ]
    last = [found for found in here if not any(c is not found and issubclass(c, found) for c in here)]
    if len(last) != 1:
        names = ", ".join(sorted(found.__name__ for found in last)) or "none"
        raise CommandFailed(f"{path} must have one worker class, but it has: {names}")
    return last[0]


def ask_in_process(
    arguments: Sequence[str], worker: type[Worker], check: str, folder: Path
) -> Reported:
    """Run one check with a worker of this process. An exception of the product comes out."""
    token = secrets.token_hex()
    with socket.create_server((HOST, 0)) as server:
        relay = [sys.executable, "-m", __name__, str(server.getsockname()[1]), token]
        judge = Judge(arguments, relay, folder)
        try:
            judge.request(check)
            judge.no_more()
            with _accept(server, judge, token) as channel:
                worker().serve(channel, reraise=True)
            return judge.result()
        finally:
            judge.close()


def _accept(server: socket.socket, judge: Judge, token: str) -> _SocketChannel:
    server.settimeout(LOOK_SECONDS)
    while True:
        try:
            connection, _ = server.accept()
        except TimeoutError:
            if not judge.is_running():
                # It raises the right error, because there is no result.
                judge.result()
            continue
        # Another program of this computer could connect too.
        if _has_token(connection, token.encode() + b"\n"):
            connection.settimeout(None)
            return _SocketChannel(connection)
        connection.close()


def _has_token(connection: socket.socket, expected: bytes) -> bool:
    """Whether the other side knows the token. Until then it gets little time, and no more bytes are read."""
    end = time.monotonic() + TOKEN_SECONDS
    sent = b""
    try:
        while len(sent) < len(expected) and (left := end - time.monotonic()) > 0:
            connection.settimeout(left)
            piece = connection.recv(len(expected) - len(sent))
            if not piece:
                break
            sent += piece
    except OSError:  # Also when the time is over.
        return False
    return hmac.compare_digest(sent, expected)


class _SocketChannel:
    def __init__(self, connection: socket.socket) -> None:
        self._connection = connection
        self._lines = connection.makefile(encoding="utf-8", newline="\n")

    def __enter__(self) -> _SocketChannel:
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    def close(self) -> None:
        """Both must close. Otherwise the relay waits, because the connection stays open."""
        self._lines.close()
        self._connection.close()

    def receive(self) -> str | None:
        return self._lines.readline() or None

    def send(self, line: str) -> None:
        self._connection.sendall(line.encode() + b"\n")


def relay(port: int, token: str) -> None:
    """Pass lines between the runner and the process that has the product."""
    with socket.create_connection((HOST, port)) as connection:
        connection.sendall(token.encode() + b"\n")

        def pass_answers() -> None:
            with connection.makefile("rb") as answers:
                for line in answers:
                    sys.stdout.buffer.write(line)
                    sys.stdout.buffer.flush()

        answers = threading.Thread(target=pass_answers, daemon=True)
        answers.start()
        for line in sys.stdin.buffer:
            connection.sendall(line)
        connection.shutdown(socket.SHUT_WR)
        answers.join()


if __name__ == "__main__":
    relay(int(sys.argv[1]), sys.argv[2])
