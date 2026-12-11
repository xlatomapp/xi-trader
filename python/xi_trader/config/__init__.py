# -------------------------------------------------------------------------------------------------
#  Copyright (C) 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
#  Modified for Xi Trader namespace migration, 2026-12-11.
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
The `config` subpackage groups the core configuration types.

Adapter, testkit, and example configurations remain in their owning packages.

"""

from xi_trader.analysis.config import TearsheetConfig
from xi_trader.backtest import BacktestDataConfig
from xi_trader.backtest import BacktestEngineConfig
from xi_trader.backtest import BacktestRunConfig
from xi_trader.backtest import BacktestVenueConfig
from xi_trader.common import CacheConfig
from xi_trader.common import DataActorConfig
from xi_trader.common import FileWriterConfig
from xi_trader.common import ImportableActorConfig
from xi_trader.common import LoggerConfig
from xi_trader.common import MessageBusConfig
from xi_trader.data import DataEngineConfig
from xi_trader.execution import ExecutionEngineConfig
from xi_trader.execution import OrderEmulatorConfig
from xi_trader.live import DataClientConfig
from xi_trader.live import ExecutionClientConfig
from xi_trader.live import InstrumentProviderConfig
from xi_trader.live import LiveDataEngineConfig
from xi_trader.live import LiveExecutionEngineConfig
from xi_trader.live import LiveNodeConfig
from xi_trader.live import LiveRiskEngineConfig
from xi_trader.live import PluginConfig
from xi_trader.live import QueueMonitorConfig
from xi_trader.live import RoutingConfig
from xi_trader.live.config import ImportableConfig
from xi_trader.live.config import ImportableFactoryConfig
from xi_trader.persistence import DataCatalogConfig
from xi_trader.persistence import RotationConfig
from xi_trader.persistence import StreamingConfig
from xi_trader.portfolio import PortfolioConfig
from xi_trader.risk import RiskEngineConfig
from xi_trader.trading import ExecutionAlgorithmConfig
from xi_trader.trading import ImportableControllerConfig
from xi_trader.trading import ImportableExecutionAlgorithmConfig
from xi_trader.trading import ImportableStrategyConfig
from xi_trader.trading import StrategyConfig


__all__ = [
    "BacktestDataConfig",
    "BacktestEngineConfig",
    "BacktestRunConfig",
    "BacktestVenueConfig",
    "CacheConfig",
    "DataActorConfig",
    "DataCatalogConfig",
    "DataClientConfig",
    "DataEngineConfig",
    "ExecutionAlgorithmConfig",
    "ExecutionClientConfig",
    "ExecutionEngineConfig",
    "FileWriterConfig",
    "ImportableActorConfig",
    "ImportableConfig",
    "ImportableControllerConfig",
    "ImportableExecutionAlgorithmConfig",
    "ImportableFactoryConfig",
    "ImportableStrategyConfig",
    "InstrumentProviderConfig",
    "LiveDataEngineConfig",
    "LiveExecutionEngineConfig",
    "LiveNodeConfig",
    "LiveRiskEngineConfig",
    "LoggerConfig",
    "MessageBusConfig",
    "OrderEmulatorConfig",
    "PluginConfig",
    "PortfolioConfig",
    "QueueMonitorConfig",
    "RiskEngineConfig",
    "RotationConfig",
    "RoutingConfig",
    "StrategyConfig",
    "StreamingConfig",
    "TearsheetConfig",
]
