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
Stream Interactive Brokers market data with the built-in DataTester actor.

Running this example connects to TWS or IB Gateway and starts subscriptions for the
configured instrument immediately, logging all received data. No orders are placed.

"""

from __future__ import annotations

from _common import default_es_future_instrument_id

from xi_trading.adapters.interactive_brokers import InteractiveBrokersDataClientConfig
from xi_trading.adapters.interactive_brokers import InteractiveBrokersDataClientFactory
from xi_trading.adapters.interactive_brokers import InteractiveBrokersInstrumentProviderConfig
from xi_trading.adapters.interactive_brokers import MarketDataType
from xi_trading.common import Environment
from xi_trading.live import LiveNode
from xi_trading.model import BarType
from xi_trading.model import ClientId
from xi_trading.model import InstrumentId
from xi_trading.model import TraderId
from xi_trading.testkit import DataTesterConfig


IB = "IB"
TRADER_ID = TraderId.from_str("TESTER-001")
HOST = "127.0.0.1"
PORT = 7497
CLIENT_ID = 101
INSTRUMENT_ID = InstrumentId.from_str(default_es_future_instrument_id())
BAR_TYPE = BarType.from_str(f"{INSTRUMENT_ID}-1-MINUTE-LAST-EXTERNAL")


def main() -> None:
    """
    Run the example.
    """
    provider_config = InteractiveBrokersInstrumentProviderConfig(
        load_ids={INSTRUMENT_ID},
    )

    node = (
        LiveNode.builder("IB-DATA-TESTER-001", TRADER_ID, Environment.LIVE)
        .add_data_client(
            None,
            InteractiveBrokersDataClientFactory(),
            InteractiveBrokersDataClientConfig(
                host=HOST,
                port=PORT,
                client_id=CLIENT_ID,
                market_data_type=MarketDataType.DELAYED,
                instrument_provider=provider_config,
            ),
        )
        .build()
    )
    node.add_builtin_actor(
        "DataTester",
        DataTesterConfig(
            client_id=ClientId.from_str(IB),
            instrument_ids=[INSTRUMENT_ID],
            bar_types=[BAR_TYPE],
            subscribe_book_deltas=True,
            subscribe_quotes=True,
            subscribe_trades=True,
            subscribe_bars=True,
            request_instruments=True,
            request_quotes=True,
            request_trades=True,
            request_bars=True,
            manage_book=True,
            log_data=True,
        ),
    )

    node.run()


if __name__ == "__main__":
    main()
