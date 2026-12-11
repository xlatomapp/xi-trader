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
Example of crypto ema cross ethusdt trade ticks.
"""

import sys
from decimal import Decimal
from pathlib import Path

import pandas as pd

from xi_trading.adapters.binance import BINANCE_VENUE
from xi_trading.backtest import BacktestEngine
from xi_trading.config import BacktestEngineConfig
from xi_trading.config import RiskEngineConfig
from xi_trading.execution import MakerTakerFeeModel
from xi_trading.model import AccountType
from xi_trading.model import BarType
from xi_trading.model import Currency
from xi_trading.model import Money
from xi_trading.model import OmsType
from xi_trading.model import TraderId
from xi_trading.testkit.providers import TestDataProvider
from xi_trading.testkit.providers import TestInstrumentProvider


sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "docs" / "tutorials"))

from ema_cross import EMACross
from ema_cross import EMACrossConfig


if __name__ == "__main__":
    engine = BacktestEngine(
        BacktestEngineConfig(
            trader_id=TraderId.from_str("BACKTESTER-001"),
            risk_engine=RiskEngineConfig(bypass=True),
        ),
    )

    ETH = Currency.from_str("ETH")
    USDT = Currency.from_str("USDT")
    engine.add_venue(
        venue=BINANCE_VENUE,
        oms_type=OmsType.NETTING,
        account_type=AccountType.CASH,
        base_currency=None,
        starting_balances=[Money(1_000_000, USDT), Money(10, ETH)],
        fee_model=MakerTakerFeeModel(
            maker_rate=Decimal("0.0001"),
            taker_rate=Decimal("0.0001"),
        ),
    )

    ETHUSDT_BINANCE = TestInstrumentProvider.ethusdt_binance()
    engine.add_instrument(ETHUSDT_BINANCE)

    ticks = TestDataProvider.trades_from_binance_csv(
        instrument=ETHUSDT_BINANCE,
        csv_name="binance/ethusdt-trades.csv",
    )
    engine.add_data(ticks)

    strategy = EMACross(
        EMACrossConfig(
            instrument_id=ETHUSDT_BINANCE.id,
            bar_type=BarType.from_str("ETHUSDT.BINANCE-250-TICK-LAST-INTERNAL"),
            trade_size=Decimal("0.10"),
            fast_ema_period=10,
            slow_ema_period=20,
        ),
    )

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
        print(engine.generate_account_report(BINANCE_VENUE))
        print(engine.generate_order_fills_report())
        print(engine.generate_positions_report())

    engine.reset()
    engine.dispose()
