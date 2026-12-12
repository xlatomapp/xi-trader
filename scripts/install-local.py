#!/usr/bin/env python3
"""Install Xi Trader from its locally built wheelhouse into a fresh venv."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import venv

def install(wheelhouse, destination):
    wheelhouse = Path(wheelhouse).resolve()
    destination = Path(destination).resolve()
    if destination.exists():
        raise ValueError("Choose a new environment directory; refusing to overwrite.")
    wheels = sorted(wheelhouse.glob("*.whl"))
    reference = [p for p in wheels if p.name.startswith("nautilus_trader-2.0.0rc11-")]
    facade = [p for p in wheels if p.name.startswith("xi_trader-0.1.0-")]
    if len(reference) != 1 or len(facade) != 1:
        raise ValueError("Expected exactly one reference wheel and one Xi wheel.")
    venv.EnvBuilder(with_pip=True).create(destination)
    python = destination / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
    subprocess.run([str(python), "-m", "pip", "install", "--no-index", "--no-deps", str(reference[0]), str(facade[0])], check=True)
    subprocess.run([str(python), "-m", "pip", "check"], check=True)
    subprocess.run([str(python), "-c", "from xi_trader.model import InstrumentId; from nautilus_trader.model import InstrumentId as Original; assert InstrumentId is Original; from xi_trader.backtest import BacktestEngine; print('Xi Trader ready')"], check=True)
    print(json.dumps({"python": str(python), "wheels": [{"name": p.name, "sha256": hashlib.file_digest(p.open("rb"), "sha256").hexdigest()} for p in (reference[0], facade[0])]}, indent=2))

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wheelhouse")
    parser.add_argument("environment")
    args = parser.parse_args()
    install(args.wheelhouse, args.environment)
