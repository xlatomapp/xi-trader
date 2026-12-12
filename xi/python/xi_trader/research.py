"""Small, deterministic research boundary around the inherited native engine.

No alternative simulator, accounting engine, or event bus is introduced.
"""
from __future__ import annotations

import csv
from dataclasses import dataclass
from decimal import Decimal
from pathlib import Path
from typing import Protocol, Iterable
from xi_trader.model import InstrumentId, Price, Quantity, QuoteTick


@dataclass(frozen=True)
class Quote:
    timestamp_ns: int
    bid: str
    ask: str
    bid_size: str
    ask_size: str

    def __post_init__(self):
        values = tuple(Decimal(x) for x in (self.bid, self.ask, self.bid_size, self.ask_size))
        if not all(x.is_finite() and x > 0 for x in values):
            raise ValueError("Prices and sizes must be positive finite decimals")
        if values[0] > values[1] or not 0 <= self.timestamp_ns < 2**64:
            raise ValueError("Crossed quote or invalid timestamp")

    def native(self, instrument_id: InstrumentId) -> QuoteTick:
        return QuoteTick(
            instrument_id, Price.from_str(self.bid), Price.from_str(self.ask),
            Quantity.from_str(self.bid_size), Quantity.from_str(self.ask_size),
            self.timestamp_ns, self.timestamp_ns,
        )


class QuoteSource(Protocol):
    """Historical quote retrieval boundary, not a new runtime feed abstraction."""

    def quotes(self) -> Iterable[Quote]: ...


@dataclass(frozen=True)
class CsvQuoteSource:
    path: Path

    def quotes(self) -> Iterable[Quote]:
        with self.path.open(newline="", encoding="utf-8") as stream:
            reader = csv.DictReader(stream)
            required = {"timestamp_ns", "bid", "ask", "bid_size", "ask_size"}
            if set(reader.fieldnames or ()) != required:
                raise ValueError("Unexpected quote CSV schema")
            for row in reader:
                yield Quote(int(row["timestamp_ns"]), row["bid"], row["ask"],
                            row["bid_size"], row["ask_size"])


def load_quotes(source: QuoteSource, instrument_id: InstrumentId) -> list[QuoteTick]:
    """Preserve source ordering; reject ambiguous or reversed event times."""
    result = []
    previous = -1
    for quote in source.quotes():
        if quote.timestamp_ns <= previous:
            raise ValueError("Quote timestamps must be strictly increasing")
        previous = quote.timestamp_ns
        result.append(quote.native(instrument_id))
    if not result:
        raise ValueError("Empty quote dataset")
    return result


def snapshot(engine, fills: Iterable[dict]) -> dict:
    """Normalize economic outcomes, excluding nondeterministic run identifiers."""
    orders = [
        {"instrument": str(o.instrument_id), "side": str(o.side),
         "quantity": str(o.quantity), "filled": str(o.filled_qty),
         "status": str(o.status)}
        for o in engine.cache.orders()
    ]
    positions = [
        {"instrument": str(p.instrument_id), "side": str(p.side),
         "quantity": str(p.quantity), "realized_pnl": str(p.realized_pnl)}
        for p in engine.cache.positions()
    ]
    result = engine.get_result()
    return {
        "total_orders": result.total_orders,
        "total_positions": result.total_positions,
        "orders": sorted(orders, key=lambda row: tuple(row.values())),
        "fills": list(fills),
        "positions": sorted(positions, key=lambda row: tuple(row.values())),
    }
