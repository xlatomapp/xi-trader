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
Stream Coinbase market data with the built-in DataTester actor.

Running this example connects to Coinbase and starts subscriptions for the configured
instrument immediately, logging all received data. No orders are placed.

"""

from __future__ import annotations

from xi_trading.adapters.coinbase import COINBASE
from xi_trading.adapters.coinbase import CoinbaseDataClientConfig
from xi_trading.adapters.coinbase import CoinbaseDataClientFactory
from xi_trading.adapters.coinbase import CoinbaseEnvironment
from xi_trading.common import Environment
from xi_trading.live import LiveNode
from xi_trading.model import BarType
from xi_trading.model import ClientId
from xi_trading.model import InstrumentId
from xi_trading.model import TraderId
from xi_trading.testkit import DataTesterConfig


TRADER_ID = TraderId.from_str("TESTER-001")
COINBASE_ENVIRONMENT = CoinbaseEnvironment.LIVE
INSTRUMENT_ID = InstrumentId.from_str(f"BTC-USD.{COINBASE}")
BAR_TYPE = BarType.from_str(f"{INSTRUMENT_ID}-1-MINUTE-LAST-EXTERNAL")


def main() -> None:
    """
    Run the example.
    """
    node = (
        LiveNode.builder("COINBASE-DATA-TESTER-001", TRADER_ID, Environment.LIVE)
        .add_data_client(
            None,
            CoinbaseDataClientFactory(),
            CoinbaseDataClientConfig(environment=COINBASE_ENVIRONMENT),
        )
        .build()
    )
    node.add_builtin_actor(
        "DataTester",
        DataTesterConfig(
            client_id=ClientId.from_str(COINBASE),
            instrument_ids=[INSTRUMENT_ID],
            bar_types=[BAR_TYPE],
            subscribe_book_deltas=True,
            subscribe_quotes=True,
            subscribe_trades=True,
            request_instruments=True,
            request_trades=True,
            request_bars=True,
            request_book_snapshot=True,
            manage_book=True,
            log_data=True,
        ),
    )

    node.run()


if __name__ == "__main__":
    main()
