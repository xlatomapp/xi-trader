import unittest

class FacadeTests(unittest.TestCase):
    def test_native_identity(self):
        from xi_trader.model import InstrumentId
        from nautilus_trader.model import InstrumentId as Original
        self.assertIs(InstrumentId, Original)

    def test_engine_identity(self):
        from xi_trader.backtest import BacktestEngine
        from nautilus_trader.backtest import BacktestEngine as Original
        self.assertIs(BacktestEngine, Original)

if __name__ == "__main__":
    unittest.main()
