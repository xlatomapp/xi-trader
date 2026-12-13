"""Offline, synthetic quote-driven strategy example; not a profitable strategy."""
from decimal import Decimal
from pathlib import Path
import json

from xi_trader.backtest import BacktestEngine, BacktestEngineConfig
from xi_trader.model import (
    AccountType, Currency, CurrencyPair, InstrumentId, Money, OmsType,
    OrderSide, Price, Quantity, Symbol, Venue,
)
from xi_trader.execution import MakerTakerFeeModel
from xi_trader.risk import RiskEngineConfig
from xi_trader.trading import Strategy, StrategyConfig
from xi_trader.research import CsvQuoteSource, load_quotes, snapshot


INSTRUMENT = InstrumentId.from_str("EURUSD.SIM")
FIXTURE = Path(__file__).with_name("fixtures") / "eurusd_quotes.csv"


class RoundTrip(Strategy):
    def __init__(self):
        super().__init__(StrategyConfig(order_id_tag="001"))
        self.count = 0
        self.fills = []
        self.bought = False
        self.sell_sent = False

    def on_start(self):
        self.subscribe_quotes(INSTRUMENT)

    def on_quote(self, quote):
        self.count += 1
        if self.count == 1:
            self.submit_order(self.order_factory.market(
                INSTRUMENT, OrderSide.BUY, Quantity.from_str("1000")))
        elif self.count >= 3 and self.bought and not self.sell_sent:
            self.sell_sent = True
            self.submit_order(self.order_factory.market(
                INSTRUMENT, OrderSide.SELL, Quantity.from_str("1000")))

    def on_order_filled(self, event):
        self.fills.append({
            "side": str(event.order_side), "qty": str(event.last_qty),
            "price": str(event.last_px), "commission": str(event.commission),
            "timestamp_ns": event.ts_event,
        })
        if event.order_side == OrderSide.BUY:
            self.bought = True


def run(source=None, *, max_notional=Decimal('10000')):
    source = CsvQuoteSource(FIXTURE) if source is None else source
    engine = BacktestEngine(BacktestEngineConfig(
        bypass_logging=True,
        risk_engine=RiskEngineConfig(
            bypass=False, max_notional_per_order={str(INSTRUMENT): max_notional},
        ),
    ))
    try:
        usd, eur = Currency.from_str("USD"), Currency.from_str("EUR")
        engine.add_venue(
            Venue("SIM"), OmsType.NETTING, AccountType.CASH,
            [Money(100000, usd), Money(0, eur)],
            fee_model=MakerTakerFeeModel(Decimal("0"), Decimal("0")),
        )
        engine.add_instrument(CurrencyPair(
            INSTRUMENT, Symbol("EURUSD"), eur, usd, 5, 0,
            Price.from_str("0.00001"), Quantity.from_str("1"), 0, 0,
        ))
        strategy = RoundTrip()
        engine.add_strategy(strategy)
        engine.add_data(load_quotes(source, INSTRUMENT))
        engine.run()
        return snapshot(engine, strategy.fills)
    finally:
        engine.dispose()


if __name__ == "__main__":
    result = run()
    print(json.dumps(result, indent=2))
    assert result["total_orders"] == 2
    assert len(result["fills"]) == 2
