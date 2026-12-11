#!/usr/bin/env python3
# -------------------------------------------------------------------------------------------------
#  Copyright (C) 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
#  Modified for Xi Trading namespace migration, 2026-12-11.
#  https://nautechsystems.io
#
#  Licensed under the GNU Lesser General Public License Version 3.0 (the "License");
#  You may not use this file except in compliance with the License.
#  You may obtain a copy of the License at https://www.gnu.org/licenses/lgpl-3.0.en.html
#
#  Unless required by applicable law or agreed to in writing, software
#  distributed under the License is distributed on an "AS IS" BASIS,
#  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
#  See the License for the specific language governing permissions and
#  limitations under the License.
# -------------------------------------------------------------------------------------------------
"""
Example of architect ax book imbalance.
"""

import os
import sys
from decimal import Decimal
from pathlib import Path

import pandas as pd

from xi_trading.adapters.databento import DatabentoDataLoader
from xi_trading.backtest import BacktestEngine
from xi_trading.config import BacktestEngineConfig
from xi_trading.execution import MakerTakerFeeModel
from xi_trading.model import AccountType
from xi_trading.model import AssetClass
from xi_trading.model import Currency
from xi_trading.model import InstrumentId
from xi_trading.model import Money
from xi_trading.model import OmsType
from xi_trading.model import PerpetualContract
from xi_trading.model import Price
from xi_trading.model import Quantity
from xi_trading.model import Symbol
from xi_trading.model import TraderId
from xi_trading.model import Venue


sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "live" / "architect_ax"))

from strategies import OrderBookImbalance
from strategies import OrderBookImbalanceConfig


USD = Currency.from_str("USD")


# *** THIS IS A TEST STRATEGY WITH NO ALPHA ADVANTAGE WHATSOEVER. ***
# *** IT IS NOT INTENDED TO BE USED TO TRADE LIVE WITH REAL MONEY. ***

if __name__ == "__main__":
    instrument_id = InstrumentId.from_str("XAU-PERP.AX")
    data_path = Path(os.environ.get("GC_DBN", "gc_gold_quotes.dbn.zst"))

    if not data_path.exists():
        raise FileNotFoundError(
            f"Databento GC MBP-1 data file not found: {data_path}\n"
            "Follow docs/tutorials/gold_book_imbalance_ax.md to download the file, "
            "or set GC_DBN to its path.",
        )

    XAU_PERP = PerpetualContract(
        instrument_id=instrument_id,
        raw_symbol=Symbol("XAU-PERP"),
        underlying="XAU",
        asset_class=AssetClass.COMMODITY,
        quote_currency=USD,
        settlement_currency=USD,
        is_inverse=False,
        price_precision=2,
        size_precision=0,
        price_increment=Price.from_str("0.01"),
        size_increment=Quantity.from_int(1),
        multiplier=Quantity.from_int(1),
        lot_size=Quantity.from_int(1),
        margin_init=Decimal("0.08"),
        margin_maint=Decimal("0.04"),
        ts_event=0,
        ts_init=0,
    )

    publishers_path = (
        Path(__file__).resolve().parents[2]
        / "crates"
        / "adapters"
        / "databento"
        / "publishers.json"
    )
    loader = DatabentoDataLoader(publishers_path)
    quotes = loader.load_quotes(
        filepath=data_path,
        instrument_id=instrument_id,
        price_precision=XAU_PERP.price_precision,
    )

    config = BacktestEngineConfig(trader_id=TraderId.from_str("BACKTESTER-001"))

    engine = BacktestEngine(config=config)

    AX = Venue("AX")
    engine.add_venue(
        venue=AX,
        oms_type=OmsType.NETTING,
        account_type=AccountType.MARGIN,
        base_currency=USD,
        starting_balances=[Money.from_str("100000 USD")],
        fee_model=MakerTakerFeeModel(
            maker_rate=Decimal("0.0002"),
            taker_rate=Decimal("0.0005"),
        ),
    )

    engine.add_instrument(XAU_PERP)
    engine.add_data(quotes)

    strategy_config = OrderBookImbalanceConfig(
        instrument_id=instrument_id,
        max_trade_size=Decimal(10),
        trigger_min_size=Decimal(1),
        trigger_imbalance_ratio=Decimal("0.10"),
        min_seconds_between_triggers=5.0,
    )

    strategy = OrderBookImbalance(config=strategy_config)
    engine.add_strategy(strategy)

    engine.run()

    with pd.option_context(
        "display.max_rows",
        100,
        "display.max_columns",
        None,
        "display.width",
        300,
    ):
        print(engine.generate_account_report(venue=AX))
        print(engine.generate_order_fills_report())
        print(engine.generate_positions_report())

    engine.reset()
    engine.dispose()
