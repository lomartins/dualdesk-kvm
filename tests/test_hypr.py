import json
import os
import socket
import tempfile
import threading
import unittest
from pathlib import Path

from dualdesk.core import Blocked
from dualdesk.hypr import Hypr, socket_path


class FakeHyprland:
    """Synthetic compositor socket: answers scripted replies, records requests."""

    def __init__(self, directory, replies):
        self.path = Path(directory) / ".socket.sock"
        self.replies = replies
        self.requests = []
        self.srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.srv.bind(str(self.path))
        self.srv.listen(8)
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        while True:
            try:
                conn, _ = self.srv.accept()
            except OSError:
                return
            with conn:
                req = conn.recv(4096).decode()
                self.requests.append(req)
                reply = self.replies(req)
                if reply is not None:
                    conn.sendall(reply)

    def close(self):
        self.srv.close()


class IPC(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.dir = Path(t.name)

    def fake(self, replies):
        f = FakeHyprland(self.dir, replies)
        self.addCleanup(f.close)
        return f

    def test_only_read_only_json_queries_are_sent(self):
        mons = [{"name": "SYN-R", "x": 0}]

        def replies(req):
            return {
                "j/cursorpos": b'{"x": 3839, "y": 500}',
                "j/monitors": json.dumps(mons).encode(),
            }[req]

        f = self.fake(replies)
        h = Hypr(f.path)
        self.assertEqual(h.cursor(), (3839, 500))
        self.assertEqual(h.monitors(), mons)
        with self.assertRaises(Blocked):
            h.query("dispatch")
        with self.assertRaises(Blocked):
            h.query("keyword")
        self.assertEqual(f.requests, ["j/cursorpos", "j/monitors"])

    def test_bad_replies_fail_closed(self):
        for body in (
            b"not json",
            b'{"x": "1", "y": 2}',
            b'{"x": 1}',
            b'{"x": 1, "y": 2, "x": 3}',
            b'{"x": NaN, "y": 2}',
            b"",
            b"[" * 70000,
        ):
            with self.subTest(body=body[:20]):
                d = tempfile.mkdtemp(dir=self.dir)
                f = FakeHyprland(d, lambda _req, b=body: b)
                self.addCleanup(f.close)
                with self.assertRaises(Blocked):
                    Hypr(f.path).cursor()

    def test_silent_compositor_times_out(self):
        f = self.fake(lambda _req: None)
        with self.assertRaises(Blocked):
            Hypr(f.path, timeout=0.2).cursor()

    def test_socket_path_validation(self):
        sig = "abc_123"
        run = self.dir / "run"
        (run / "hypr" / sig).mkdir(parents=True)
        env = {"XDG_RUNTIME_DIR": str(run), "HYPRLAND_INSTANCE_SIGNATURE": sig}
        with self.assertRaises(Blocked):  # missing
            socket_path(env)
        sock = run / "hypr" / sig / ".socket.sock"
        sock.write_text("")
        with self.assertRaises(Blocked):  # regular file, not a socket
            socket_path(env)
        sock.unlink()
        s = socket.socket(socket.AF_UNIX)
        s.bind(str(sock))
        self.addCleanup(s.close)
        self.assertEqual(socket_path(env), sock)
        with self.assertRaises(Blocked):  # foreign owner
            socket_path(env, uid=os.getuid() + 1)
        for bad in (
            {"XDG_RUNTIME_DIR": str(run), "HYPRLAND_INSTANCE_SIGNATURE": "../x"},
            {"XDG_RUNTIME_DIR": "relative", "HYPRLAND_INSTANCE_SIGNATURE": sig},
            {"XDG_RUNTIME_DIR": str(run)},
        ):
            with self.subTest(env=bad), self.assertRaises(Blocked):
                socket_path(bad)


if __name__ == "__main__":
    unittest.main()
