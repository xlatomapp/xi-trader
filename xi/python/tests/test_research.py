import importlib.util
from pathlib import Path
import tempfile
import unittest

from xi_trader.model import InstrumentId
from xi_trader.research import Quote, CsvQuoteSource, load_quotes


class MemorySource:
    def __init__(self, rows):
        self.rows = rows

    def quotes(self):
        return iter(self.rows)


class ResearchTests(unittest.TestCase):
    def test_reject_invalid_quotes(self):
        for bid, ask in [("2", "1"), ("NaN", "1"), ("0", "1")]:
            with self.subTest(bid=bid), self.assertRaises(ValueError):
                Quote(1, bid, ask, "1", "1")

    def test_empty_and_reverse_rejected(self):
        a = Quote(1, "1.00", "1.01", "1", "1")
        b = Quote(2, "1.00", "1.01", "1", "1")
        for rows in [[], [b, a], [a, a]]:
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                load_quotes(MemorySource(rows), InstrumentId.from_str("EURUSD.SIM"))

    def test_custom_source(self):
        rows = [Quote(1, "1.00", "1.01", "1", "1")]
        ticks = load_quotes(MemorySource(rows), InstrumentId.from_str("EURUSD.SIM"))
        self.assertEqual(ticks[0].ts_event, 1)

    def test_csv_schema(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "quotes.csv"
            path.write_text("wrong\n1\n")
            with self.assertRaises(ValueError):
                list(CsvQuoteSource(path).quotes())

    def test_native_round_trip(self):
        root = Path(__file__).resolve().parents[3]
        path = root / "examples/python/round_trip.py"
        spec = importlib.util.spec_from_file_location("round_trip", path)
        example = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(example)
        first = example.run()
        second = example.run(MemorySource(list(CsvQuoteSource(example.FIXTURE).quotes())))
        self.assertEqual(first, second)
        self.assertEqual(first["total_orders"], 2)
        self.assertEqual(len(first["fills"]), 2)
        self.assertTrue(first["positions"])
        self.assertTrue(all(row["quantity"] == "0" for row in first["positions"]))


if __name__ == "__main__":
    unittest.main()
