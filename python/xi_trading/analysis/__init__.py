# ruff: noqa: E402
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
Performance analysis and reporting tools for trading results.
"""

from xi_trading._fixup import fixup_module_names
from xi_trading._libxi.analysis import *  # noqa: F403 (undefined-local-with-import-star)


fixup_module_names(globals(), __name__)
del fixup_module_names

from xi_trading.analysis.config import GridLayout as GridLayout
from xi_trading.analysis.config import (
    TearsheetBarsWithFillsChart as TearsheetBarsWithFillsChart,
)
from xi_trading.analysis.config import TearsheetChart as TearsheetChart
from xi_trading.analysis.config import TearsheetConfig as TearsheetConfig
from xi_trading.analysis.config import TearsheetCustomChart as TearsheetCustomChart
from xi_trading.analysis.config import TearsheetDistributionChart as TearsheetDistributionChart
from xi_trading.analysis.config import TearsheetDrawdownChart as TearsheetDrawdownChart
from xi_trading.analysis.config import TearsheetEquityChart as TearsheetEquityChart
from xi_trading.analysis.config import (
    TearsheetMonthlyReturnsChart as TearsheetMonthlyReturnsChart,
)
from xi_trading.analysis.config import (
    TearsheetRollingSharpeChart as TearsheetRollingSharpeChart,
)
from xi_trading.analysis.config import TearsheetRunInfoChart as TearsheetRunInfoChart
from xi_trading.analysis.config import TearsheetStatsTableChart as TearsheetStatsTableChart
from xi_trading.analysis.config import (
    TearsheetYearlyReturnsChart as TearsheetYearlyReturnsChart,
)
from xi_trading.analysis.reporter import ReportProvider as ReportProvider
from xi_trading.analysis.statistic import PortfolioStatistic as PortfolioStatistic
from xi_trading.analysis.tearsheet import create_bars_with_fills as create_bars_with_fills
from xi_trading.analysis.tearsheet import create_drawdown_chart as create_drawdown_chart
from xi_trading.analysis.tearsheet import create_equity_curve as create_equity_curve
from xi_trading.analysis.tearsheet import (
    create_monthly_returns_heatmap as create_monthly_returns_heatmap,
)
from xi_trading.analysis.tearsheet import (
    create_returns_distribution as create_returns_distribution,
)
from xi_trading.analysis.tearsheet import create_rolling_sharpe as create_rolling_sharpe
from xi_trading.analysis.tearsheet import create_tearsheet as create_tearsheet
from xi_trading.analysis.tearsheet import (
    create_tearsheet_from_stats as create_tearsheet_from_stats,
)
from xi_trading.analysis.tearsheet import create_yearly_returns as create_yearly_returns
from xi_trading.analysis.tearsheet import get_chart as get_chart
from xi_trading.analysis.tearsheet import list_charts as list_charts
from xi_trading.analysis.tearsheet import register_chart as register_chart
from xi_trading.analysis.tearsheet import register_tearsheet_chart as register_tearsheet_chart
from xi_trading.analysis.themes import get_theme as get_theme
from xi_trading.analysis.themes import list_themes as list_themes
from xi_trading.analysis.themes import register_theme as register_theme
