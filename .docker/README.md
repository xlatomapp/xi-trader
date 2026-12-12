# Docker services

## Postgres (local testing)

Postgres integration tests run on Linux when a Postgres instance is available.

### Start Postgres and init schema

From the repo root:

```bash
make init-services
```

This starts the Postgres container (from this `docker-compose.yml`), waits for it, and applies the schema (`schema/sql/types.sql`, `tables.sql`, `functions.sql`, `partitions.sql`).

Credentials (default): user `xi_trader`, password `pass`, database `xi_trader`, port `5432`.

### Run Postgres tests

**Python:**

```bash
make sync
make build-debug
uv run --project python --no-sync pytest python/tests/integration/test_live_node_cache.py
```

Run `make init-services` first to start PostgreSQL and Redis and initialize the schema.

**Rust:**

```bash
POSTGRES_HOST=localhost POSTGRES_PORT=5432 POSTGRES_USERNAME=xi_trader POSTGRES_PASSWORD=pass POSTGRES_DATABASE=xi_trader \
  cargo test -p xi-infrastructure --features postgres -- --test-threads=1
```

### Start Postgres only (no schema)

```bash
docker compose -f .docker/docker-compose.yml up -d postgres
```

Then from repo root: `make init-db` to apply the schema.

### Stop / purge

- `make stop-services` - stop containers (data preserved).
- `make purge-services` - stop and remove volumes.
