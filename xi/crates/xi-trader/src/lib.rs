pub use xi_engine as engine;
pub use xi_engine::{backtest, common, core, parent, parent_execution, trading};
pub use xi_model as model;
#[cfg(test)]
mod tests {
    #[test]
    fn model_type_identity() {
        let _: Option<xi_model::identifiers::InstrumentId> = None::<xi_engine::model::identifiers::InstrumentId>;
    }
}
