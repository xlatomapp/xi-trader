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
Test logging behavior.
"""

import subprocess
import sys
import textwrap

from xi_trading.common import LogColor
from xi_trading.common import Logger
from xi_trading.common import LogLevel
from xi_trading.common import init_tracing
from xi_trading.common import log_header
from xi_trading.common import log_sysinfo
from xi_trading.common import logger_flush
from xi_trading.common import logger_log
from xi_trading.common import logging_clock_set_realtime_mode
from xi_trading.common import logging_clock_set_static_mode
from xi_trading.common import logging_clock_set_static_time
from xi_trading.common import tracing_is_initialized
from xi_trading.core import UUID4
from xi_trading.model import TraderId


def test_logger_methods_and_name() -> None:
    """
    Test logger methods and name.
    """
    logger = Logger("TestLogger")

    assert logger.name == "TestLogger"

    logger.trace("trace", LogColor.GREEN)
    for method_name, color in [
        ("debug", LogColor.GREEN),
        ("info", LogColor.GREEN),
        ("warning", LogColor.GREEN),
        ("error", LogColor.GREEN),
        ("exception", LogColor.RED),
    ]:
        getattr(logger, method_name)(method_name, color)

    logger.flush()


def test_logger_methods_accept_omitted_color() -> None:
    """
    Test logger methods accept omitted color.
    """
    logger = Logger("TestLogger")
    for method_name in ["trace", "debug", "info", "warning", "error", "exception"]:
        getattr(logger, method_name)(method_name)

    logger._log(LogLevel.INFO, message="log")
    logger.flush()


def test_logging_raw_functions() -> None:
    """
    Test logging raw functions.
    """
    logger_log(LogLevel.INFO, LogColor.NORMAL, "CommonTests", "hello")
    log_header(TraderId("TRADER-001"), "machine", UUID4(), "CommonTests")
    log_sysinfo("CommonTests")
    logger_flush()


def test_init_tracing_before_logging_succeeds_in_fresh_process() -> None:
    """
    Test init tracing before logging succeeds in fresh process.
    """
    script = textwrap.dedent(
        """
        import tempfile

        from xi_trading.common import LogLevel
        from xi_trading.common import init_logging
        from xi_trading.common import init_tracing
        from xi_trading.core import UUID4
        from xi_trading.model import TraderId

        init_tracing()

        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as directory:
            guard = init_logging(
                trader_id=TraderId("TRADER-001"),
                instance_id=UUID4(),
                level_stdout=LogLevel.INFO,
                level_file=LogLevel.DEBUG,
                directory=directory,
                file_name="common-log",
                is_colored=False,
                is_bypassed=True,
                print_config=False,
            )

            assert guard is not None
        """,
    )

    result = subprocess.run(
        [sys.executable, "-c", script],
        capture_output=True,
        check=False,
        text=True,
        encoding="utf-8",
    )

    assert result.returncode == 0, result.stderr


def test_logging_clock_mode_functions_are_callable() -> None:
    """
    Test logging clock mode functions are callable.
    """
    logging_clock_set_static_mode()
    logging_clock_set_static_time(123)
    logging_clock_set_realtime_mode()


def test_init_tracing_sets_initialized_flag() -> None:
    """
    Test init tracing sets initialized flag.
    """
    if not tracing_is_initialized():
        init_tracing()

    assert tracing_is_initialized() is True
