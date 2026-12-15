import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch, Mock

import batch
import quota
import referee as r


class Resume(TestCase):
    def setUp(self):
        output = patch("builtins.print")
        output.start()
        self.addCleanup(output.stop)
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        # Simulate the original upload on this host. Last-bit differences
        # in trig functions can change the XT digest across platforms.
        original = {name: hashlib.sha256(r.fixture(name, "x_t")[1]).hexdigest()
                    for name in ("block", "lens", "bore", "sector")}
        history = patch.dict(batch.HISTORY, original)
        history.start()
        self.addCleanup(history.stop)
        self.base = self.root / ".referee"
        self.base.mkdir()
        self.studio = "/partstudios/d/" + "a"*24 + "/w/" + "b"*24 + "/e/" + "c"*24
        (self.base / "sector-x_t.studio").write_text(self.studio)
        self.deadline = self.base / "onshape-retry-utc"
        self.log = self.root / "REFEREE.md"
        self.log.write_text("| Onshape Free | 1038 | 0 | 1462 | unknown | 2099-01-01 |\n")

    @patch("referee.request")
    def test_cached_history_precedes_backoff(self, request):
        self.deadline.write_text("2099-01-01T00:00:00+00:00")
        self.assertTrue(batch.run(["block", "lens", "bore"], self.root))
        with self.assertRaises(r.RateLimited):
            batch.run(["sector"], self.root)
        request.assert_not_called()

    @patch("referee.request")
    def test_sector_export_only_and_redo_local_decode(self, request):
        values, xt = r.fixture("sector", "x_t")
        request.return_value = xt
        with patch("referee.decode", side_effect=r.RefereeError("reader failed")):
            self.assertFalse(batch.run(["sector"], self.root))
        self.deadline.write_text("2099-01-01T00:00:00+00:00")
        self.assertTrue(batch.run(["sector"], self.root))
        self.assertTrue(batch.run(["sector"], self.root))
        request.assert_called_once_with(self.studio + "/parasolid?version=12.0", binary=True)
        self.assertEqual(self.log.read_text().count("return | 5/9/6"), 1)

    @patch("referee.request")
    def test_resumable_translation(self, request):
        key = "d"*24
        request.side_effect = [{"requestState": "ACTIVE", "id": key},
                               r.RateLimited("retry later", 600)]
        with patch("referee.time.sleep"):
            self.assertFalse(batch.run(["union", "rims"], self.root))
        self.assertTrue(self.deadline.exists())
        self.deadline.unlink()
        request.reset_mock()
        request.side_effect = [{"requestState": "DONE", "resultElementIds": ["e"*24]},
                               r.fixture("union", "x_t")[1]]
        self.assertTrue(batch.run(["union"], self.root))
        self.assertEqual(request.call_args_list[0].args, ("/translations/" + key,))
        self.assertEqual(request.call_count, 2)

    @patch("referee.request")
    def test_no_import_outside_synthetic_workspace(self, request):
        (self.base / "sector-x_t.studio").write_text(self.studio + "?untrusted")
        self.assertFalse(batch.run(["sector"], self.root))
        request.assert_not_called()

    @patch("referee.request")
    def test_small_batches_only_once_per_digest(self, request):
        names = ["union", "rims", "offset"]
        created = {"requestState": "DONE", "resultElementIds": ["d"*24]}
        request.side_effect = [obj for n in names for obj in (created, r.fixture(n, "x_t")[1])]
        pause = Mock()
        for _ in range(2):
            self.assertTrue(batch.run(names, self.root, pause))
        self.assertEqual(request.call_count, 6)
        self.assertEqual(pause.call_count, 2)
        with self.assertRaises(r.RefereeError):
            batch.run(names + ["sector"], self.root)

    @patch("referee.request")
    def test_changed_input_does_not_reuse_sector_studio(self, request):
        values, xt = r.fixture("sector", "x_t")
        created = {"requestState": "DONE", "resultElementIds": ["d"*24]}
        request.side_effect = [created, xt]
        with patch("referee.fixture", return_value=(values, xt+b" ")):
            self.assertTrue(batch.run(["sector"], self.root))
        self.assertEqual(request.call_count, 2)
        self.assertTrue(request.call_args_list[0].args[0].startswith("/translations/"))

    @patch("referee.time.time", return_value=0.25)
    def test_http_date_rounds_up_and_bad_headers_stop(self, now):
        self.assertEqual(r.retry_seconds("Thu, 01 Jan 1970 02:00:00 GMT"), 7200)
        with self.assertRaises(r.RateLimited):
            r.retry_seconds("unknown")

    def test_reserve_and_uncertain_response(self):
        with self.assertRaises(quota.Stop):
            quota.reserve()
        self.log.write_text("| Onshape Free | 2199 | 0 | 301 | unknown | 2099-01-01 |\n")
        with quota.session(self.root):
            quota.reserve()
        with quota.session(self.root):
            with self.assertRaises(quota.Stop):
                quota.reserve()
        self.assertEqual(quota.Budget.read(self.root).remaining, 300)

    @patch.dict(r.os.environ, {"ONSHAPE_ACCESS_KEY": "test", "ONSHAPE_SECRET_KEY": "test"})
    @patch("referee.http.client.HTTPSConnection")
    def test_redirect_and_header_stop(self, connect):
        redirect = Mock(status=307)
        redirect.getheader.side_effect = {"Location": "https://cad.onshape.com/export",
                                          "X-Rate-Limit-Remaining": "301"}.get
        accepted = Mock(status=200)
        accepted.getheader.return_value = "299"
        accepted.read.return_value = b"synthetic"
        connect.return_value.getresponse.side_effect = [redirect, accepted]
        with quota.session(self.root):
            self.assertEqual(r.export("/studio"), b"synthetic")
            with self.assertRaises(quota.Stop):
                r.export("/studio")
        self.assertEqual(connect.call_count, 2)
        self.assertIn("| 2 | 1460 | 299 |", self.log.read_text())

    def test_endpoint_floor_survives_other_successes_and_reload(self):
        create = quota.scope("/documents", True)
        lookup = quota.scope("/documents" + batch.workspace(self.studio) + "/elements", False)
        native = quota.scope(self.studio + "/featurescript", True)
        self.assertEqual((create, lookup, native), ("create", "elements", "evaluate"))
        ws = batch.workspace(self.studio)
        self.assertEqual(quota.scope(self.studio + "/parasolid?version=12.0", False), "export")
        self.assertEqual(quota.scope("/translations" + ws, True), "upload")
        self.assertEqual(quota.scope("/translations/" + "a"*24, False), "poll")
        with quota.session(self.root):
            reply = Mock(status=200)
            reply.getheader.return_value = "200"
            quota.reserve(create).response(reply)
            with self.assertRaises(quota.Stop):
                quota.reserve(create)
            reply.getheader.return_value = "1000"
            quota.reserve(lookup).response(reply)
        with quota.session(self.root):
            for endpoint in (create, None):
                with self.assertRaises(quota.Stop):
                    quota.reserve(endpoint)
            reply.status = 402
            quota.reserve(native).response(reply)
        with quota.session(self.root):
            with self.assertRaises(quota.Stop):
                quota.reserve(lookup)

    def test_annual_floor_is_global_and_unknown_headers_fail_closed(self):
        for row in ("2200 | 0 | 300 | 500", "1000 | 0 | 1500 | 200"):
            self.log.write_text(f"| Onshape Free | {row} | 2099-01-01 |\n")
            with quota.session(self.root):
                for scope in quota.SCOPES:
                    with self.assertRaises(quota.Stop):
                        quota.reserve(scope)

    def test_refund_errors_and_stop_on_exhaustion(self):
        with quota.session(self.root):
            for status in (429, 503, 402):
                response = Mock(status=status)
                response.getheader.return_value = None
                quota.reserve().response(response)
            with self.assertRaises(quota.Stop):
                quota.reserve()
        self.assertIn("| 0 | 1462 | 0 |", self.log.read_text())

    def test_malformed_ledger_stops_before_network(self):
        self.log.write_text("missing")
        with self.assertRaises(quota.Stop):
            batch.run(["sector"], self.root)
