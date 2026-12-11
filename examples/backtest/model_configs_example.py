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
Example of model configs.
"""

from decimal import Decimal

from xi_trading.backtest import BacktestNode
from xi_trading.common import LogLevel
from xi_trading.config import BacktestDataConfig
from xi_trading.config import BacktestEngineConfig
from xi_trading.config import BacktestRunConfig
from xi_trading.config import BacktestVenueConfig
from xi_trading.config import DataCatalogConfig
from xi_trading.config import LoggerConfig
from xi_trading.execution import FixedFeeModel
from xi_trading.execution import MakerTakerFeeModel
from xi_trading.execution import PerContractFeeModel
from xi_trading.execution import ProbabilisticFillModel
from xi_trading.execution import StaticLatencyModel
from xi_trading.model import AccountType
from xi_trading.model import BookType
from xi_trading.model import InstrumentId
from xi_trading.model import Money
from xi_trading.model import XiDataType
from xi_trading.model import OmsType
from xi_trading.model import TraderId


if __name__ == "__main__":
    # Configure backtest engine
    engine_config = BacktestEngineConfig(
        trader_id=TraderId("BACKTESTER-001"),
        logging=LoggerConfig(stdout_level=LogLevel.INFO),
    )

    fill_model = ProbabilisticFillModel(
        prob_fill_on_limit=0.95,
        prob_slippage=0.05,
        random_seed=42,
    )

    maker_taker_fee_model = MakerTakerFeeModel(
        maker_rate=Decimal("0.0001"),
        taker_rate=Decimal("0.0002"),
    )

    fixed_fee_model = FixedFeeModel(
        commission=Money.from_str("1.50 USD"),
        charge_commission_once=True,
    )

    per_contract_fee_model = PerContractFeeModel(
        commission=Money.from_str("0.01 USD"),
    )

    recurring_fixed_fee_model = FixedFeeModel(
        commission=Money.from_str("2.00 USD"),
        charge_commission_once=False,
    )

    latency_model = StaticLatencyModel(
        base_latency_nanos=5_000_000,
        insert_latency_nanos=2_000_000,
        update_latency_nanos=3_000_000,
        cancel_latency_nanos=1_000_000,
    )

    # Create venue configs with different models
    venue_config1 = BacktestVenueConfig(
        name="NASDAQ",
        oms_type=OmsType.NETTING,
        account_type=AccountType.CASH,
        starting_balances=["1000000 USD"],
        book_type=BookType.L1_MBP,
        fill_model=fill_model,
        fee_model=maker_taker_fee_model,
        latency_model=latency_model,
    )

    venue_config2 = BacktestVenueConfig(
        name="NYSE",
        oms_type=OmsType.NETTING,
        account_type=AccountType.CASH,
        starting_balances=["1000000 USD"],
        book_type=BookType.L1_MBP,
        fill_model=fill_model,
        fee_model=fixed_fee_model,
        latency_model=latency_model,
    )

    venue_config3 = BacktestVenueConfig(
        name="CME",
        oms_type=OmsType.NETTING,
        account_type=AccountType.MARGIN,
        starting_balances=["1000000 USD"],
        book_type=BookType.L1_MBP,
        fill_model=fill_model,
        fee_model=per_contract_fee_model,
        latency_model=latency_model,
    )

    # Create venue config with custom fixed fee model
    venue_config4 = BacktestVenueConfig(
        name="BATS",
        oms_type=OmsType.NETTING,
        account_type=AccountType.CASH,
        starting_balances=["1000000 USD"],
        book_type=BookType.L1_MBP,
        fill_model=fill_model,
        fee_model=recurring_fixed_fee_model,
        latency_model=latency_model,
    )

    # Create data config (this is just a placeholder - you would need actual data)
    data_config = BacktestDataConfig(
        data_type=XiDataType.QuoteTick,
        catalog=DataCatalogConfig(path="./data"),
        instrument_id=InstrumentId.from_str("AAPL.NASDAQ"),
    )

    # Create BacktestRunConfig
    run_config = BacktestRunConfig(
        engine=engine_config,
        venues=[venue_config1, venue_config2, venue_config3, venue_config4],
        data=[data_config],
    )

    # Create and run the backtest node
    node = BacktestNode([run_config])

    # Note: This example won't actually run without proper data
    # results = node.run()

    print("Example of passing model objects to BacktestVenueConfig")
    print(f"Venue 1 fee model: {venue_config1.fee_model}")
    print(f"Venue 2 fee model: {venue_config2.fee_model}")
    print(f"Venue 3 fee model: {venue_config3.fee_model}")
    print(f"Venue 4 fee model: {venue_config4.fee_model}")
    print(f"Fill model: {venue_config1.fill_model}")
    print(f"Latency model: {venue_config1.latency_model}")
