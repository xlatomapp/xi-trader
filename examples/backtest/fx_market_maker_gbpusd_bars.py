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
Example of fx market maker gbpusd bars.
"""

from decimal import Decimal

import pandas as pd

from xi_trading.backtest import BacktestEngine
from xi_trading.config import BacktestEngineConfig
from xi_trading.execution import MakerTakerFeeModel
from xi_trading.execution import ProbabilisticFillModel
from xi_trading.model import AccountType
from xi_trading.model import Currency
from xi_trading.model import Money
from xi_trading.model import OmsType
from xi_trading.model import Quantity
from xi_trading.model import TraderId
from xi_trading.model import Venue
from xi_trading.testkit.providers import TestDataProvider
from xi_trading.testkit.providers import TestInstrumentProvider
from xi_trading.trading import GridMarketMakerConfig


if __name__ == "__main__":
    engine = BacktestEngine(
        BacktestEngineConfig(trader_id=TraderId.from_str("BACKTESTER-001")),
    )

    SIM = Venue("SIM")
    USD = Currency.from_str("USD")
    engine.add_venue(
        venue=SIM,
        oms_type=OmsType.NETTING,
        account_type=AccountType.MARGIN,
        base_currency=USD,
        starting_balances=[Money(10_000_000, USD)],
        fill_model=ProbabilisticFillModel(
            prob_fill_on_limit=0.2,
            prob_slippage=0.5,
            random_seed=42,
        ),
        fee_model=MakerTakerFeeModel(
            maker_rate=Decimal("0.00002"),
            taker_rate=Decimal("0.00002"),
        ),
    )

    GBPUSD_SIM = TestInstrumentProvider.default_fx_ccy("GBP/USD", SIM)
    engine.add_instrument(GBPUSD_SIM)

    quotes = TestDataProvider.quotes_from_fxcm_bars(
        instrument=GBPUSD_SIM,
        bid_csv="fxcm/gbpusd-m1-bid-2012.csv",
        ask_csv="fxcm/gbpusd-m1-ask-2012.csv",
        max_rows=10_000,
    )
    engine.add_data(quotes)

    engine.add_builtin_strategy(
        "GridMarketMaker",
        GridMarketMakerConfig(
            instrument_id=GBPUSD_SIM.id,
            max_position=Quantity.from_int(1_500_000),
            trade_size=Quantity.from_int(500_000),
            num_levels=3,
            grid_step_bps=5,
            skew_factor=0.5,
            requote_threshold_bps=2,
        ),
    )
    engine.run()

    with pd.option_context(
        "display.max_rows",
        100,
        "display.max_columns",
        None,
        "display.width",
        300,
    ):
        print(engine.generate_account_report(SIM))
        print(engine.generate_order_fills_report())
        print(engine.generate_positions_report())

    engine.reset()
    engine.dispose()
