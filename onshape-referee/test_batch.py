from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

import batch
import referee as r


class Resume(TestCase):
    def setUp(self):
        output = patch("builtins.print")
        output.start()
        self.addCleanup(output.stop)
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.base = self.root / "target"
        self.base.mkdir()
        self.studio = "/partstudios/d/" + "a"*24 + "/w/" + "b"*24 + "/e/" + "c"*24
        (self.base / "sector-x_t.studio").write_text(self.studio)
        self.deadline = self.base / "onshape-retry-utc"
        self.log = self.root / "REFEREE.md"

    @patch("referee.request")
    def test_backoff_before_any_calls(self, request):
        self.deadline.write_text("2099-01-01T00:00:00+00:00")
        with self.assertRaises(r.RateLimited):
            batch.run("sector", self.root)
        request.assert_not_called()
        self.assertFalse(self.log.exists())

    @patch.dict(r.os.environ, {"ONSHAPE_ACCESS_KEY": "test", "ONSHAPE_SECRET_KEY": "test"})
    @patch("sys.argv", ["referee.py", "--live", "--case", "sector"])
    @patch("sys.stderr")
    @patch("referee.request")
    def test_workspace_setup_shares_the_batch_deadline(self, request, stderr):
        request.side_effect = r.RateLimited("wait", 83120)
        with patch("referee.ROOT", self.root):
            with self.assertRaises(SystemExit):
                r.main()
            limit = self.deadline.read_text()
            with self.assertRaises(r.RateLimited):
                batch.run("sector", self.root)
            with self.assertRaises(SystemExit):
                r.main()
            self.assertEqual(limit, self.deadline.read_text())
            request.assert_called_once()
            self.assertFalse(self.log.exists())

    @patch("referee.time.time", return_value=0.25)
    def test_http_date_rounds_up_and_bad_headers_stop(self, now):
        self.assertEqual(r.retry_seconds("Thu, 01 Jan 1970 02:00:00 GMT"), 7200)
        with self.assertRaises(r.RateLimited):
            r.retry_seconds("unknown")

    @patch("referee.request")
    def test_cached_sector_and_resumable_translation(self, request):
        values, xt = r.fixture("sector", "x_t")
        key = "d"*24
        request.side_effect = [xt, {"requestState": "ACTIVE", "id": key},
                               r.RateLimited("retry later", 600)]
        with patch("referee.time.sleep"):
            self.assertFalse(batch.run("sector", self.root, lambda _: None))
        self.assertEqual(request.call_args_list[0].args[0], self.studio + "/parasolid?version=12.0")
        self.assertTrue(self.deadline.exists())
        self.assertIn("return | 5/9/6", self.log.read_text())
        self.deadline.unlink()
        request.reset_mock()
        request.side_effect = [{"requestState": "DONE", "resultElementIds": ["e"*24]}, xt]
        with patch("referee.measure", return_value=("REST", values[:5])):
            self.assertTrue(batch.run("sector", self.root, lambda _: None))
            self.assertTrue(batch.run("sector", self.root, lambda _: None))
        self.assertEqual(request.call_args_list[0].args, ("/translations/" + key,))
        self.assertEqual(request.call_count, 2)
        self.assertEqual(self.log.read_text().count("return | 5/9/6"), 2)

    @patch("referee.request")
    def test_no_import_outside_synthetic_workspace(self, request):
        (self.base / "sector-x_t.studio").write_text(self.studio + "?untrusted")
        with self.assertRaises(r.RefereeError):
            batch.run("sector", self.root)
        request.assert_not_called()

    @patch("referee.request")
    def test_operations_one_at_a_time(self, request):
        for name in ("union", "rims", "offset"):
            values, xt = r.fixture(name, "x_t")
            template = [{"elementType": "PARTSTUDIO", "name": "Part Studio 1", "id": "f"*24}]
            created = {"requestState": "DONE", "resultElementIds": ["d"*24]}
            request.side_effect = [template, created, xt, created, xt]
            with patch("referee.construct", return_value=values), \
                    patch("referee.measure", return_value=("REST", values[:5])):
                self.assertTrue(batch.run(name, self.root, lambda _: None))
            self.assertEqual(request.call_count, 5)
            request.reset_mock()
