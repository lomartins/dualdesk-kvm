import importlib.machinery
import importlib.util
import unittest
from pathlib import Path

P = Path(__file__).resolve().parents[1] / "scripts/linux/dualdesk-wayle"
L = importlib.machinery.SourceFileLoader("dualdesk_wayle", str(P))
S = importlib.util.spec_from_loader("dualdesk_wayle", L)
M = importlib.util.module_from_spec(S)
L.exec_module(M)


class Widget(unittest.TestCase):
    def test_states(self):
        self.assertEqual(M.classify({"kb_location": "linux", "mouse_where": "linux"})[0], "linux")
        self.assertEqual(M.classify({"kb_location": "mac", "mouse_where": "mac"})[0], "mac")
        self.assertEqual(M.classify({"kb_location": "mac", "mouse_where": "linux"})[0], "split")
        self.assertEqual(M.classify(None)[0], "unknown")

    def test_target(self):
        self.assertEqual(M.target("linux"), "mac")
        self.assertEqual(M.target("mac"), "linux")
        self.assertEqual(M.target("split"), "linux")


if __name__ == "__main__":
    unittest.main()
