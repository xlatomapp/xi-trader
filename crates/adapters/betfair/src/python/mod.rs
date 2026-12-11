// -------------------------------------------------------------------------------------------------
//  Copyright (C) 2015-2026 Nautech Systems Pty Ltd. All rights reserved.
//  Modified for Xi Trading namespace migration, 2026-12-11.
//  https://nautechsystems.io
//
//  Licensed under the GNU Lesser General Public License Version 3.0 (the "License");
//  You may not use this file except in compliance with the License.
//  You may obtain a copy of the License at https://www.gnu.org/licenses/lgpl-3.0.en.html
//
//  Unless required by applicable law or agreed to in writing, software
//  distributed under the License is distributed on an "AS IS" BASIS,
//  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//  See the License for the specific language governing permissions and
//  limitations under the License.
// -------------------------------------------------------------------------------------------------

//! Python bindings for the Betfair adapter.

pub mod config;
pub mod factories;

use pyo3::prelude::*;
use xi_common::factories::{ClientConfig, DataClientFactory, ExecutionClientFactory};
use xi_core::{
    python::{to_pyruntime_err, to_pyvalue_err},
    register_pyo3_constants,
};
use xi_system::get_global_pyo3_registry;

use crate::{
    common::consts::{BETFAIR, BETFAIR_CLIENT_ID, BETFAIR_VENUE},
    config::{BetfairDataClientConfig, BetfairExecutionClientConfig},
    factories::{BetfairDataClientFactory, BetfairExecutionClientFactory},
};

#[expect(clippy::needless_pass_by_value)]
fn extract_betfair_data_factory(
    py: Python<'_>,
    factory: Py<PyAny>,
) -> PyResult<Box<dyn DataClientFactory>> {
    match factory.extract::<BetfairDataClientFactory>(py) {
        Ok(factory) => Ok(Box::new(factory)),
        Err(e) => Err(to_pyvalue_err(format!(
            "Failed to extract BetfairDataClientFactory: {e}"
        ))),
    }
}

#[expect(clippy::needless_pass_by_value)]
fn extract_betfair_exec_factory(
    py: Python<'_>,
    factory: Py<PyAny>,
) -> PyResult<Box<dyn ExecutionClientFactory>> {
    match factory.extract::<BetfairExecutionClientFactory>(py) {
        Ok(factory) => Ok(Box::new(factory)),
        Err(e) => Err(to_pyvalue_err(format!(
            "Failed to extract BetfairExecutionClientFactory: {e}"
        ))),
    }
}

#[expect(clippy::needless_pass_by_value)]
fn extract_betfair_data_config(
    py: Python<'_>,
    config: Py<PyAny>,
) -> PyResult<Box<dyn ClientConfig>> {
    match config.extract::<BetfairDataClientConfig>(py) {
        Ok(config) => Ok(Box::new(config)),
        Err(e) => Err(to_pyvalue_err(format!(
            "Failed to extract BetfairDataClientConfig: {e}"
        ))),
    }
}

#[expect(clippy::needless_pass_by_value)]
fn extract_betfair_exec_config(
    py: Python<'_>,
    config: Py<PyAny>,
) -> PyResult<Box<dyn ClientConfig>> {
    match config.extract::<BetfairExecutionClientConfig>(py) {
        Ok(config) => Ok(Box::new(config)),
        Err(e) => Err(to_pyvalue_err(format!(
            "Failed to extract BetfairExecutionClientConfig: {e}"
        ))),
    }
}

/// Betfair adapter Python module.
///
/// Exposed through `xi_trading.adapters.betfair`.
///
/// # Errors
///
/// Returns an error if module initialization fails.
#[pymodule]
pub fn betfair(_py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    register_pyo3_constants!(
        "xi_trading.adapters.betfair",
        m,
        BETFAIR,
        BETFAIR_CLIENT_ID = *BETFAIR_CLIENT_ID,
        BETFAIR_VENUE = *BETFAIR_VENUE,
    );
    m.add_class::<BetfairDataClientConfig>()?;
    m.add_class::<BetfairDataClientFactory>()?;
    m.add_class::<BetfairExecutionClientConfig>()?;
    m.add_class::<BetfairExecutionClientFactory>()?;

    let registry = get_global_pyo3_registry();

    if let Err(e) =
        registry.register_factory_extractor(BETFAIR.to_string(), extract_betfair_data_factory)
    {
        return Err(to_pyruntime_err(format!(
            "Failed to register Betfair data factory extractor: {e}"
        )));
    }

    if let Err(e) =
        registry.register_exec_factory_extractor(BETFAIR.to_string(), extract_betfair_exec_factory)
    {
        return Err(to_pyruntime_err(format!(
            "Failed to register Betfair exec factory extractor: {e}"
        )));
    }

    if let Err(e) = registry.register_config_extractor(
        "BetfairDataClientConfig".to_string(),
        extract_betfair_data_config,
    ) {
        return Err(to_pyruntime_err(format!(
            "Failed to register Betfair data config extractor: {e}"
        )));
    }

    if let Err(e) = registry.register_config_extractor(
        "BetfairExecutionClientConfig".to_string(),
        extract_betfair_exec_config,
    ) {
        return Err(to_pyruntime_err(format!(
            "Failed to register Betfair exec config extractor: {e}"
        )));
    }

    Ok(())
}
