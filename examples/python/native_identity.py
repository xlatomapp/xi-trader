"""Minimal Xi Trader installation smoke example; no network or live credentials."""
from xi_trader.model import InstrumentId
from nautilus_trader.model import InstrumentId as ReferenceInstrumentId
from xi_trader.backtest import BacktestEngine

instrument = InstrumentId.from_str("ETHUSDT.BINANCE")
assert type(instrument) is ReferenceInstrumentId
print(instrument)
print(BacktestEngine.__name__)
