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
Stream Tardis market data with the built-in DataTester actor.

Running this example connects to Tardis Machine and starts subscriptions for the
configured instrument immediately, logging all received data. It expects Tardis
Machine at `TARDIS_MACHINE_WS_URL` (default `ws://localhost:8001`) and uses
`TARDIS_API_KEY` to load instrument metadata. No orders are placed.

"""

from __future__ import annotations

import os

from xi_trading.adapters.tardis import StreamNormalizedRequestOptions
from xi_trading.adapters.tardis import TardisDataClientConfig
from xi_trading.adapters.tardis import TardisDataClientFactory
from xi_trading.common import Environment
from xi_trading.live import LiveNode
from xi_trading.model import ClientId
from xi_trading.model import InstrumentId
from xi_trading.model import TraderId
from xi_trading.testkit import DataTesterConfig


TARDIS = "TARDIS"
TRADER_ID = TraderId.from_str("TESTER-001")
INSTRUMENT_ID = InstrumentId.from_str("BTCUSDT-PERP.BINANCE")
TARDIS_WS_URL = os.getenv("TARDIS_MACHINE_WS_URL", "ws://localhost:8001")
STREAM_OPTIONS = StreamNormalizedRequestOptions.from_json(
    b'{"exchange":"binance-futures","symbols":["BTCUSDT"],"dataTypes":["trade","quote"]}',
)


def main() -> None:
    """
    Run the example.
    """
    node = (
        LiveNode.builder("TARDIS-DATA-TESTER-001", TRADER_ID, Environment.SANDBOX)
        .add_data_client(
            None,
            TardisDataClientFactory(),
            TardisDataClientConfig(
                tardis_ws_url=TARDIS_WS_URL,
                stream_options=[STREAM_OPTIONS],
            ),
        )
        .build()
    )
    node.add_builtin_actor(
        "DataTester",
        DataTesterConfig(
            client_id=ClientId.from_str(TARDIS),
            instrument_ids=[INSTRUMENT_ID],
            subscribe_quotes=True,
            subscribe_trades=True,
            subscribe_mark_prices=True,
            subscribe_index_prices=True,
            subscribe_funding_rates=True,
            manage_book=True,
            log_data=True,
        ),
    )

    node.run()


if __name__ == "__main__":
    main()
