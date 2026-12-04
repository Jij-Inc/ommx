# Install and Run the OMMX CLI

The `ommx` command lets you inspect and exchange Artifacts, manage the Local
Registry, and obtain bundled agent plugins and skills. You can run it as a
standalone executable or from the OMMX Python package.

To use the CLI included in the stable Python SDK, follow the [installation guide](../getting_started/install.md).

## Use the CLI included in the Python package

The Python SDK includes the `ommx` console command. From your working project or checkout root, run
it in the environment prepared by the installation guide:

```bash
uv run --no-sync ommx --help
```

The command uses the same installed SDK as your Python code. No separate CLI
installation is needed.

## Install the standalone executable

With the Rust toolchain installed, run

```bash
cargo install --locked --version 3.0.0 --features cli ommx
ommx --help
```

To build an unreleased revision, run `cargo install --locked --path rust/ommx --features cli` from the checkout root.

## Check the version and available commands

```bash
uv run --no-sync ommx --version
uv run --no-sync ommx --help
uv run --no-sync ommx inspect --help
```

For the standalone executable, use `ommx` in place of `uv run --no-sync ommx`.
OMMX manages Rust and Python SDK versions independently; `ommx --version`
reports the Rust CLI version, including when invoked from Python.

To obtain and install the bundled agent plugin or individual skill, continue to
[Install OMMX Agent Plugins and Skills](agent_skills.md). For ref deletion,
restoration, and garbage collection, see
{ref}`Local Registry cleanup <experiment-cleanup-workflow>`.
