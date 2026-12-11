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
Test execution with the built-in ExecTester strategy on public Binance data.

Running this example streams public Binance Spot data while the sandbox matching engine
simulates execution locally. The ExecTester opens a position with an IOC order,
maintains post-only limit quotes on both sides of the book, then cancels all orders and
closes all positions on stop. No credentials or real funds are involved.

"""

from __future__ import annotations

from decimal import Decimal

from xi_trading.adapters.binance import BinanceDataClientConfig
from xi_trading.adapters.binance import BinanceDataClientFactory
from xi_trading.adapters.binance import BinanceEnvironment
from xi_trading.adapters.binance import BinanceProductType
from xi_trading.adapters.binance import BinanceSpotMarketDataMode
from xi_trading.adapters.sandbox import SandboxExecutionClientConfig
from xi_trading.adapters.sandbox import SandboxExecutionClientFactory
from xi_trading.common import Environment
from xi_trading.config import LiveRiskEngineConfig
from xi_trading.execution import MakerTakerFeeModel
from xi_trading.live import LiveNode
from xi_trading.model import AccountId
from xi_trading.model import ClientId
from xi_trading.model import Currency
from xi_trading.model import InstrumentId
from xi_trading.model import Money
from xi_trading.model import Quantity
from xi_trading.model import StrategyId
from xi_trading.model import TimeInForce
from xi_trading.model import TraderId
from xi_trading.model import Venue
from xi_trading.testkit import ExecTesterConfig


# WARNING: With DRY_RUN = False, this tester submits orders to the configured
# environment and may use real funds. Set DRY_RUN = True to connect without
# submitting orders or sending shutdown cancel/close commands.
DRY_RUN = False
BINANCE = "BINANCE"
TRADER_ID = TraderId.from_str("TESTER-001")
ACCOUNT_ID = AccountId.from_str("BINANCE-SANDBOX-001")
VENUE = Venue.from_str(BINANCE)
STRATEGY_ID = StrategyId.from_str("EXEC_TESTER-001")
INSTRUMENT_ID = InstrumentId.from_str(f"BTCUSDT.{BINANCE}")
ORDER_QTY = "0.001"
CURRENCY = "USDT"
STARTING_BALANCE = "100000"
TOB_OFFSET_TICKS = 500


def main() -> None:
    """
    Run the example.
    """
    node = (
        LiveNode.builder("SANDBOX-EXEC-TESTER-001", TRADER_ID, Environment.SANDBOX)
        .with_reconciliation(reconciliation=False)
        .with_risk_engine_config(LiveRiskEngineConfig(bypass=True))
        .add_data_client(
            None,
            BinanceDataClientFactory(),
            BinanceDataClientConfig(
                product_type=BinanceProductType.SPOT,
                environment=BinanceEnvironment.LIVE,
                spot_market_data_mode=BinanceSpotMarketDataMode.Json,
            ),
        )
        .add_simulated_exec_client(
            BINANCE,
            SandboxExecutionClientFactory(),
            SandboxExecutionClientConfig(
                venue=VENUE,
                starting_balances=[
                    Money(float(STARTING_BALANCE), Currency.from_str(CURRENCY)),
                ],
                account_id=ACCOUNT_ID,
                fee_model=MakerTakerFeeModel(
                    maker_rate=Decimal("0.001"),
                    taker_rate=Decimal("0.001"),
                ),
            ),
        )
        .build()
    )
    node.add_builtin_strategy(
        "ExecTester",
        ExecTesterConfig(
            strategy_id=STRATEGY_ID,
            instrument_id=INSTRUMENT_ID,
            client_id=ClientId.from_str(BINANCE),
            external_order_instrument_ids=[INSTRUMENT_ID],
            order_qty=Quantity.from_str(ORDER_QTY),
            subscribe_book=True,
            subscribe_quotes=True,
            subscribe_trades=True,
            open_position_on_start_qty=Decimal(ORDER_QTY),
            open_position_on_first_quote=True,
            open_position_time_in_force=TimeInForce.IOC,
            enable_limit_buys=True,
            enable_limit_sells=True,
            tob_offset_ticks=TOB_OFFSET_TICKS,
            use_post_only=True,
            cancel_orders_on_stop=True,
            close_positions_on_stop=True,
            reduce_only_on_stop=False,
            dry_run=DRY_RUN,
            log_data=False,
        ),
    )

    node.run()


if __name__ == "__main__":
    main()
