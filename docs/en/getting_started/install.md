# Install the Python SDK and adapters

Install the Python SDK from PyPI to use the stable 3.x release. Choose the source checkout if you need an unreleased change.

| Installation | Choose it when |
|---|---|
| Stable 3.x release | You want to start with published packages. A compatible wheel avoids building the SDK locally. |
| `main` | You need a change that is available on the development branch. |

Start with the SDK and add an adapter when you need a solver.

Install [uv](https://docs.astral.sh/uv/getting-started/installation/). These instructions use Python 3.12, which uv can install if needed.

(install-python-sdk)=
## 1. Install the Python SDK

### Stable 3.x release

Create a working project outside the OMMX repository:

```sh
uv init --bare --python 3.12 ommx-work
cd ommx-work
uv add --python 3.12 "ommx>=3.0.0,<4"
```

This selects a compatible 3.x release and records the dependencies in `pyproject.toml` and `uv.lock`. Run subsequent commands for this route from `ommx-work`.

### main

Also install [Git](https://git-scm.com/), the [stable Rust toolchain](https://www.rust-lang.org/tools/install), and your operating system's C/C++ build tools. This route builds the SDK's Rust extension from source.

```sh
git clone --branch main https://github.com/Jij-Inc/ommx.git
cd ommx
uv sync --locked --package ommx --no-default-groups --python 3.12
```

Run subsequent commands for this route from the checkout root. uv installs the checked-out SDK with the dependencies recorded in the repository's `uv.lock`. Add adapters from this same checkout.

### Check the environment

Both routes create a `.venv`. From the directory for your chosen route, run:

```sh
uv run --no-sync python -c "from importlib.metadata import version; from ommx import Instance; print(version('ommx')); print(Instance.minimize())"
```

To run an example saved as a script, use `uv run --no-sync python example.py`. Transforming a problem with {meth}`~ommx.Instance.prepare`, checking {class}`~ommx.InstanceClass` membership, and evaluating a candidate as a {class}`~ommx.Solution` require only the SDK. Downloading public problems from {mod}`MIPLIB or QPLIB <ommx.dataset>` requires network access on the first retrieval.

(install-adapters)=
## 2. Add an adapter when you need a solver

Use the commands for the same installation route as your SDK. For published packages, `uv add` resolves the SDK and adapters together in your working project. For `main`, `--inexact` keeps other adapters and Notebook packages you have already added.

(install-pyscipopt-adapter)=
### PySCIPOpt Adapter

Stable 3.x release:

```sh
uv add "ommx-pyscipopt-adapter>=3.0.0,<4"
```

main:

```sh
uv sync --locked --package ommx-pyscipopt-adapter --no-default-groups --inexact
```

The {class}`~ommx_pyscipopt_adapter.OMMXPySCIPOptAdapter` Reference contains complete examples of a knapsack model and result analysis, native special constraints, and explicit preparation followed by solving.

(install-highs-adapter)=
### HiGHS Adapter

Stable 3.x release:

```sh
uv add "ommx-highs-adapter>=3.0.0,<4"
```

main:

```sh
uv sync --locked --package ommx-highs-adapter --no-default-groups --inexact
```

The {class}`~ommx_highs_adapter.OMMXHighsAdapter` Reference includes a complete example of preparing special constraints and solving the resulting model. It constructs its own input and needs only HiGHS and the SDK. To run the {mod}`Adapter comparison example <ommx.adapter>`, install both HiGHS and PySCIPOpt, then add matplotlib as described below.

(install-python-mip-adapter)=
### Python-MIP Adapter

Stable 3.x release:

```sh
uv add "ommx-python-mip-adapter>=3.0.0,<4"
```

main:

```sh
uv sync --locked --package ommx-python-mip-adapter --no-default-groups --inexact
```

Use {class}`~ommx_python_mip_adapter.OMMXPythonMIPAdapter` to solve an OMMX problem, or {func}`~ommx_python_mip_adapter.model_to_instance` to import an existing Python-MIP model.

(install-openjij-adapter)=
### OpenJij Adapter

Stable 3.x release:

```sh
uv add "ommx-openjij-adapter>=3.0.0,<4"
```

main:

```sh
uv sync --locked --package ommx-openjij-adapter --no-default-groups --inexact
```

This also installs OpenJij itself. Other adapters and solver license setup are unnecessary. The {class}`~ommx_openjij_adapter.OMMXOpenJijSAAdapter` Reference contains a small example from choosing penalty weights to selecting a returned candidate. The optional [TSP Notebook](../examples/tsp_sampling_with_openjij_adapter) uses matplotlib to draw routes.

## 3. Add Notebook and plotting tools when needed

For your PyPI-based project, record additional tools as dependencies:

```sh
uv add ipykernel
```

For the `main` checkout, add them to its environment:

```sh
uv pip install ipykernel
```

In a Jupyter-capable editor, select your chosen directory's `.venv` as the kernel. To register it with an existing Jupyter environment, run the following and select “OMMX Book” in the Notebook:

```sh
uv run --no-sync python -m ipykernel install --user --name ommx-book --display-name "OMMX Book"
```

For plotting, use `uv add matplotlib` in your PyPI-based project or `uv pip install matplotlib` in the `main` checkout.

## Update the environment

In your PyPI-based project, update the SDK and all adapters recorded in the project together:

```sh
uv sync --upgrade
```

For `main`:

```sh
git pull --ff-only
uv sync --locked --package ommx --no-default-groups --inexact
```

Repeat the `main` installation commands for the adapters you use so that they match the SDK checkout. Restart active Notebook kernels after updating either environment.

(install-cli)=
## Optional: manage Artifacts with the CLI

The SDK includes the [OMMX CLI](../how_to/cli.md). From either environment, run:

```sh
uv run --no-sync ommx --version
uv run --no-sync ommx --help
```

To install the standalone 3.0.0 CLI with the Rust toolchain, run

```sh
cargo install --locked --version 3.0.0 --features cli ommx
ommx --version
ommx --help
```

The CLI reports the Rust SDK version. Rust and Python SDK versions are managed independently.
