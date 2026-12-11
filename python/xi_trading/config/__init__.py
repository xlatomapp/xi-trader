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
The `config` subpackage groups the core configuration types.

Adapter, testkit, and example configurations remain in their owning packages.

"""

from xi_trading.analysis.config import TearsheetConfig
from xi_trading.backtest import BacktestDataConfig
from xi_trading.backtest import BacktestEngineConfig
from xi_trading.backtest import BacktestRunConfig
from xi_trading.backtest import BacktestVenueConfig
from xi_trading.common import CacheConfig
from xi_trading.common import DataActorConfig
from xi_trading.common import FileWriterConfig
from xi_trading.common import ImportableActorConfig
from xi_trading.common import LoggerConfig
from xi_trading.common import MessageBusConfig
from xi_trading.data import DataEngineConfig
from xi_trading.execution import ExecutionEngineConfig
from xi_trading.execution import OrderEmulatorConfig
from xi_trading.live import DataClientConfig
from xi_trading.live import ExecutionClientConfig
from xi_trading.live import InstrumentProviderConfig
from xi_trading.live import LiveDataEngineConfig
from xi_trading.live import LiveExecutionEngineConfig
from xi_trading.live import LiveNodeConfig
from xi_trading.live import LiveRiskEngineConfig
from xi_trading.live import PluginConfig
from xi_trading.live import QueueMonitorConfig
from xi_trading.live import RoutingConfig
from xi_trading.live.config import ImportableConfig
from xi_trading.live.config import ImportableFactoryConfig
from xi_trading.persistence import DataCatalogConfig
from xi_trading.persistence import RotationConfig
from xi_trading.persistence import StreamingConfig
from xi_trading.portfolio import PortfolioConfig
from xi_trading.risk import RiskEngineConfig
from xi_trading.trading import ExecutionAlgorithmConfig
from xi_trading.trading import ImportableControllerConfig
from xi_trading.trading import ImportableExecutionAlgorithmConfig
from xi_trading.trading import ImportableStrategyConfig
from xi_trading.trading import StrategyConfig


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
