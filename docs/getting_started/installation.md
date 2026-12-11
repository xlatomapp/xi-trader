# Installation

Xi Trading is an unvalidated source-only M0 baseline. No Xi binary wheels, package index, or supported-platform CI claims exist yet. The inherited build requirements are Rust 1.100.1, Python 3.13–3.15, uv >=0.13,<0.14 and the pinned maturin version. Use a credential-free development environment.

## From source

It's possible to install from source using pip if you first install the build dependencies as specified in the `pyproject.toml`.

### 1. Install rustup

Install [rustup](https://rustup.rs/) (the Rust toolchain installer):

```bash tab="Linux/macOS"
curl https://sh.rustup.rs -sSf | sh
```

```powershell tab="Windows"
# Download and install rustup-init.exe from https://win.rustup.rs/x86_64
# Also install "Desktop development with C++" via Build Tools for Visual Studio 2022
```

Verify: `rustc --version`

### 2. Enable cargo

Enable `cargo` in the current shell:

```bash tab="Linux/macOS"
source $HOME/.cargo/env
```

```powershell tab="Windows"
# Start a new PowerShell session
```

### 3. Install clang

Install [clang](https://clang.llvm.org/) (a C language frontend for LLVM). On Linux this also installs [lld](https://lld.llvm.org/), which is configured as the Rust linker for faster builds:

```bash tab="Linux"
sudo apt-get install clang lld
```

```powershell tab="Windows"
# 1. Add Clang via Visual Studio Installer:
#    Modify > C++ Clang tools for Windows (latest) > Modify
# 2. Add to PATH:
[System.Environment]::SetEnvironmentVariable('path', "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Tools\Llvm\x64\bin\;" + $env:Path,"User")
```

Verify: `clang --version`

### 4. Install uv

Install [uv](https://docs.astral.sh/uv/getting-started/installation):

```bash tab="Linux/macOS"
curl -LsSf https://astral.sh/uv/install.sh | sh
```

```powershell tab="Windows"
irm https://astral.sh/uv/install.ps1 | iex
```

### 5. Clone and sync dependencies

Extract the supplied Xi Trading source archive and enter its root, then sync dependencies:

```bash
make sync
```

To select Python 3.15 or install documentation dependencies, see
[environment setup](../developer_guide/environment_setup.md#1-install-dependencies).

For development hosts and CI runner images, see the
[single source of truth for versions](../developer_guide/environment_setup.md#single-source-of-truth-for-versions)
before installing pinned tools.


### 6. Set environment variables

The uv project environment lives at `python/.venv`, beside `python/pyproject.toml`. Run direct uv
project commands from `python/` or pass `--project python` from the repository root.

Set environment variables for PyO3 compilation (Linux and macOS only). Run these commands from
the repository root after `make sync` in Bash or Zsh. For Fish commands, see the developer guide's
[environment setup](../developer_guide/environment_setup.md#4-configure-environment-variables).
Set `PYO3_PYTHON` in each shell to this checkout's `python/.venv/bin/python`; replace any saved
export that still points to the root `.venv/bin/python`.

```bash
# Set the Python executable path for PyO3
export PYO3_PYTHON="$PWD/python/.venv/bin/python"

# Linux only: Set the library path for the uv-managed Python runtime
PYTHON_LIB_DIR="$("$PYO3_PYTHON" -c 'import sysconfig; print(sysconfig.get_config_var("LIBDIR"))')"
export LD_LIBRARY_PATH="$PYTHON_LIB_DIR${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

# Required for Rust tests when using uv-installed Python
export PYTHONHOME="$("$PYO3_PYTHON" -c 'import sys; print(sys.base_prefix)')"
```

:::note
The `LD_LIBRARY_PATH` export is Linux-specific and not needed on macOS.

The `PYTHONHOME` variable is required when running `make cargo-test` with a `uv`-installed Python.
Without it, tests that depend on PyO3 may fail to locate the Python runtime.
:::

### 7. Build Python from source

This path builds the PyO3 package from the `python/` directory and installs it into `python/.venv`.
Use it from a XiTrading source checkout when a development wheel is not available for your
platform or when you need local Rust changes.

From the repository root:

```bash
make build-debug
```

This target syncs the development dependencies in `python/.venv` and builds the Rust extension with
maturin. It uses `target/` for Cargo artifacts. Use `make py-stubs` to regenerate the Python type stubs.

Verify the local package imports with the project environment:

```bash
uv run --project python --no-sync python -c "import xi_trading; import xi_trading._libxi"
```

No live venue connection is needed.

For direct commands and test targets, see the [Python package README][python-readme].

[python-readme]: ../../python/README.md

## Redis

Using [Redis](https://redis.io) with XiTrading is **optional** and only required if configured as the backend for a cache database or [message bus](../concepts/message_bus.md).

:::info
The minimum supported Redis version is 6.2 (required for [streams](https://redis.io/docs/latest/develop/data-types/streams/) functionality).
:::

For a quick setup, we recommend using a [Redis Docker container](https://hub.docker.com/_/redis/). You can find an example setup in the `.docker` directory,
or run the following command to start a container:

```bash
docker run -d --name redis -p 6379:6379 redis:latest
```

This command will:

- Pull the latest version of Redis from Docker Hub if it's not already downloaded.
- Run the container in detached mode (`-d`).
- Name the container `redis` for easy reference.
- Expose Redis on the default port 6379, making it accessible to XiTrading on your machine.

To manage the Redis container:

- Start it with `docker start redis`
- Stop it with `docker stop redis`

:::tip
We recommend using [Redis Insight](https://redis.io/insight/) as a GUI to visualize and debug Redis data efficiently.
:::

## Precision mode

XiTrading supports two precision modes for its core value types (`Price`, `Quantity`, `Money`),
which differ in their internal bit-width and maximum decimal precision.

- **High-precision**: 128-bit integers with up to 16 decimals of precision, and a larger value range.
- **Standard-precision**: 64-bit integers with up to 9 decimals of precision, and a smaller value range.

:::note
The source Python build enables high-precision (128-bit) mode by default.

For pure Rust crates, high-precision works on all platforms (including Windows) since Rust handles
`i128`/`u128` via software emulation. The default is standard-precision unless you explicitly enable
the `high-precision` feature flag.
:::

:::note
Performance benchmarks comparing the modes are pending.
:::

### Build configuration

The precision mode is selected at compile time through the `high-precision` Rust feature flag.
The Python package enables this flag in the maturin build features (see `python/pyproject.toml`),
so source builds default to high-precision. For a standard-precision (64-bit) Python build,
remove `high-precision` from the maturin feature list, then build as usual:

```bash
make build-debug
```

### Rust feature flag

To enable high-precision (128-bit) mode in Rust, add the `high-precision` feature to your `Cargo.toml`:

```toml
[dependencies]
xi-model = { path = "crates/model", features = ["high-precision"] }
```

:::info
See the [Value Types](../concepts/overview.md#value-types) specifications for more details.
:::
