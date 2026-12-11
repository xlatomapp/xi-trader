# Live

```{eval-rst}
.. automodule:: xi_trading.live
   :show-inheritance:
   :inherited-members:
   :members:
   :member-order: bysource
```

## Python adapter clients

Override hooks are documented in the [adapter interface](../developer_guide/python_adapters.md).
This API listing shows public methods; see the guide for ownership and migration rules.

```{eval-rst}
.. automodule:: xi_trading.live.clients
   :members: DataClientFactory, DataClient, MarketDataClient, ExecutionClientFactory, ExecutionClient
   :show-inheritance:
   :inherited-members:
   :member-order: bysource
```

## Python instrument providers

```{eval-rst}
.. automodule:: xi_trading.live.providers
   :members: InstrumentProvider
   :member-order: bysource
```

## Importable adapter configuration

See `ImportableConfig` and `ImportableFactoryConfig` in the [configuration API](config.md).
