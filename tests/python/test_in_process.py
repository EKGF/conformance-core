"""Tests for the connection between the relay and this process: only the relay gets in."""
from __future__ import annotations

import socket
import threading
import time
from collections.abc import Callable, Iterator
from typing import cast

import pytest

from conformance_core import in_process
from conformance_core.command import Judge

TOKEN = "0123456789abcdef"


class RunningJudge:
    """A command that has not ended."""

    def is_running(self) -> bool:
        return True


@pytest.fixture
def server(monkeypatch: pytest.MonkeyPatch) -> Iterator[socket.socket]:
    monkeypatch.setattr(in_process, "TOKEN_SECONDS", 0.5)
    with socket.create_server((in_process.HOST, 0)) as server:
        yield server


def silent(_: socket.socket) -> None:
    """Sends nothing, and stays."""


def endless_line(stranger: socket.socket) -> None:
    stranger.setblocking(False)
    stranger.send(b"x" * 10_000_000)  # As much as fits.


def slow(stranger: socket.socket) -> None:
    """Each byte comes in time, but all together they take too long."""

    def drip() -> None:
        try:
            for byte in TOKEN * 4:
                stranger.send(byte.encode())
                time.sleep(0.2)
        except OSError:
            pass  # The other side has closed the connection.

    threading.Thread(target=drip, daemon=True).start()


def sends(content: bytes) -> Callable[[socket.socket], None]:
    return lambda stranger: stranger.sendall(content)


def leaves(stranger: socket.socket) -> None:
    stranger.sendall(TOKEN[:5].encode())
    stranger.shutdown(socket.SHUT_WR)


@pytest.mark.parametrize("act", [
    pytest.param(silent, id="silent"),
    pytest.param(sends(b"f" * len(TOKEN) + b"\n"), id="wrong-token"),
    pytest.param(sends(TOKEN.encode() + b"0\n"), id="longer-token"),
    pytest.param(sends(TOKEN[:5].encode() + b"\n"), id="shorter-token"),
    pytest.param(endless_line, id="endless-line"),
    pytest.param(sends(b"\xff" * len(TOKEN) + b"\n"), id="not-utf-8"),
    pytest.param(slow, id="slow"),
    pytest.param(leaves, id="leaves"),
])
def test_only_the_relay_gets_in(
    server: socket.socket, act: Callable[[socket.socket], None]
) -> None:
    address = server.getsockname()
    with socket.create_connection(address) as stranger, socket.create_connection(address) as relay:
        act(stranger)
        relay.sendall(TOKEN.encode() + "\n{é}\n".encode())
        started = time.monotonic()
        with in_process._accept(server, cast(Judge, RunningJudge()), TOKEN) as channel:
            assert time.monotonic() - started < 1.5
            assert channel.receive() == "{é}\n"
            channel.send("answer")
            relay.settimeout(5)
            assert relay.recv(100) == b"answer\n"
            assert _is_closed(stranger)
            # A question may come late. The time limit was only for the token.
            threading.Timer(0.8, relay.sendall, (b"late\n",)).start()
            assert channel.receive() == "late\n"


def _is_closed(connection: socket.socket) -> bool:
    connection.settimeout(5)
    try:
        return connection.recv(1) == b""
    except TimeoutError:
        return False
    except ConnectionError:
        return True
