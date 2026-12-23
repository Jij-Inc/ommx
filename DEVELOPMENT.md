README for Developers of OMMX
==============================

Taskfile
---------
This project uses [Taskfile](https://taskfile.dev/#/) to manage development tasks. See https://taskfile.dev/installation/ for installation.
You can get a list of available tasks by running `task -l` in the root directory of the project.

> [!NOTE]
> When you run `task` command, it will automatically detect the `Taskfile.yml` from current directory or parent directories.
> If you run `task` command on `proto/` directory, `proto/Taskfile.yml` is used, i.e. commands only defined there are available.
> Each sub-directory `Taskfile.yml` are included in the parent `Taskfile.yml`,
> e.g. `task rust` in `proto/` is exposed as `task proto:rust` in the root directory.

Code Map
========

[`lean/`](./lean/)
-------------------

The independent Lean project formalizes the mathematical semantics for
proof-carrying presolve and special-constraint recovery. It does not depend on
the OMMX Rust SDK or protobuf schema.

Install Lean through `elan`, then run:

```shell
task lean:cache
task lean:check
```

See [`lean/README.md`](./lean/README.md) for the formal contract, module map,
scope, and non-goals.

[`proto/`](./proto/)
--------------------
- OMMX Message schema is defined in `*.proto` files under this directory.
- Managed by [`buf`](https://buf.build/docs/introduction), see its configuration in [`buf.yaml`](./proto/buf.yaml).

### Setup development environment

- Install [buf](https://buf.build/docs/cli/installation/)
- Install [protoc](https://grpc.io/docs/protoc-installation/)

### Generate Rust and Python codes from `*.proto`

```shell
task proto
```

[`rust/`](./rust/)
-------------------

| Directory | crates.io | Description |
|:----------|:---------:|:------------|
| [`rust/ommx/`](./rust/ommx/) | [![ommx](https://img.shields.io/crates/v/ommx)](https://crates.io/crates/ommx) | OMMX Rust SDK |
| [`rust/ommx-core/`](./rust/ommx-core/) | [![ommx-core](https://img.shields.io/crates/v/ommx-core)](https://crates.io/crates/ommx-core) | Scalar-generic core instance model and transformations (`0.x.y`, experimental API) |
| [`rust/ommx-pyo3-bridge/`](./rust/ommx-pyo3-bridge/) | [![ommx-pyo3-bridge](https://img.shields.io/crates/v/ommx-pyo3-bridge)](https://crates.io/crates/ommx-pyo3-bridge) | Typed conversion from Rust OMMX values to canonical Python OMMX classes |
| [`rust/protogen/`](./rust/protogen/) | Not for release | Rust code generator from `*.proto` |
| [`rust/dataset/`](./rust/dataset/) | Not for release | CLI tool for creating and uploading OMMX Artifact for dataset, e.g. MIPLIB2017 |

### Setup development environment

Install [rustup](https://www.rust-lang.org/tools/install):

```shell
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

`cargo` will setup everything when it is called.

### Run tests

```shell
task rust:test
```

Note that this only tests the Rust SDK, not the Rust codes in Python SDK.

### Versioning

The published Rust SDK crates use the same workspace version and follow
[semantic versioning](https://semver.org/). This includes `ommx`,
`ommx-derive`, and `ommx-pyo3-bridge`.
Note that the version of Rust SDK is independent from the schema version `ommx.v1` and that of Python SDK.

```shell
task rust:set-version -- 2.0.0
```

`ommx-core` has its own independent `0.x.y` version (experimental API) and is
excluded from `task rust:set-version`. Breaking changes to `ommx-core`'s API
bump its minor version (which also updates the exact `=` requirement in
`rust/ommx/Cargo.toml`):

```shell
cargo set-version -p ommx-core --bump minor
```

Note that this requires [cargo-edit](https://github.com/killercup/cargo-edit).

### Release Rust SDK

The Rust SDK is released to [crates.io](https://crates.io/) from the [GitHub Actions workflow](https://github.com/Jij-Inc/ommx/actions/workflows/release_rust.yml). What you have to do is just to push a tag in a format `rust-x.y.z`. Be sure that actual version is determined by `Cargo.toml` not by the tag name.

`ommx-core` and `ommx-pyo3-bridge` each require a one-time release bootstrap
because crates.io trusted publishing can only be configured after a crate's
first release:

- **`ommx-core` (before the first `ommx` release that depends on it):** because
  `ommx` depends on `ommx-core` with an exact `=` requirement, publish the
  first `ommx-core` version (`0.1.0`) manually with a regular crates.io token
  **from the exact commit that gets the `rust-x.y.z` tag**, and configure
  `.github/workflows/release_rust.yml` as its trusted publisher before pushing
  that tag. The workflow checks the crates.io sparse index and skips
  `cargo publish -p ommx-core` when that exact version is already published,
  then proceeds to publish `ommx`; if `ommx-core` source changed after the
  manual `0.1.0` publish without bumping `ommx-core`, skipping would release
  `ommx` against the older published `0.1.0` crate without an error. Subsequent
  releases bump and publish `ommx-core` automatically via trusted publishing.
- **`ommx-pyo3-bridge`:** after the first Rust tag workflow publishes the
  same-version `ommx` crate, publish `ommx-pyo3-bridge` manually from that tag
  with a regular crates.io token. Then configure
  `.github/workflows/release_rust.yml` as its trusted publisher and add the
  bridge back to the workflow's `publish` job. Until this first published
  bridge version provides a registry baseline, the required Rust semver job
  checks `ommx` only. Add `ommx-pyo3-bridge` to that job after the bootstrap.

Two mechanisms normally keep the version on the `main` branch current:

- When Rust SDK is released, the patch version is automatically bumped up via a Pull Request.
- The required `cargo-semver-checks` job checks published Rust crates. A pull
  request containing a breaking change should be merged together with the
  required version bump.

[`python/`](./python/)
----------------------

| Name | PyPI |
|:---- |:---- |
| [OMMX Python SDK](./python/ommx) | [![ommx](https://img.shields.io/pypi/v/ommx)](https://pypi.org/project/ommx/) |
| [OMMX Python-MIP Adapter](./python/ommx-python-mip-adapter) | [![ommx-python-mip-adapter](https://img.shields.io/pypi/v/ommx-python-mip-adapter)](https://pypi.org/project/ommx-python-mip-adapter/) |
| [OMMX PySCIPOpt Adapter](./python/ommx-pyscipopt-adapter) | [![ommx-pyscipopt-adapter](https://img.shields.io/pypi/v/ommx-pyscipopt-adapter)](https://pypi.org/project/ommx-pyscipopt-adapter/) |
| [OMMX OpenJij Adapter](./python/ommx-openjij-adapter) | [![ommx-openjij-adapter](https://img.shields.io/pypi/v/ommx-openjij-adapter)](https://pypi.org/project/ommx-openjij-adapter/) |

Python packages are managed by [uv workspace](https://docs.astral.sh/uv/concepts/projects/workspaces/)

### Setup development environment

First, install [uv](https://docs.astral.sh/uv/getting-started/installation/) and Rust toolchain as above, then run:

```shell
task python:sync
```

This command lets `uv` create a venv and install the required packages including the OMMX Python SDK and adapters.

### Run tests

```shell
task python:test
```

### Versioning

The OMMX Python SDK and adapters are versioned together with [semantic versioning](https://semver.org/).
Note that the version of Python SDK is independent from the schema version `ommx.v1` and that of Rust SDK.

To update the version of Python SDK to `x.y.z`, run:

```shell
task python:set-version -- x.y.z
```

This will bump up the all versions of Python SDK and adapters and its dependencies.

### Release Python SDK and adapters

The Python SDK and adapters are released to [PyPI](https://pypi.org/) from the [GitHub Actions workflow](https://github.com/Jij-Inc/ommx/actions/workflows/release_python.yml). What you have to do is just to push a tag in a format `python-x.y.z`. Be sure that actual version is determined by `pyproject.toml` not by the tag name.

- The patch version is automatically bumped up via a Pull Request when Python SDK is released.
- Different from Rust SDK, there is no automatic semver check for Python SDK. So, you have to manually update the version number.

[`docs/`](./docs/)
-------------------

Sphinx builds the [English Book](https://jij-inc-ommx.readthedocs-hosted.com/en/latest/) from [docs/en](./docs/en/) and the [Japanese Book](https://jij-inc-ommx.readthedocs-hosted.com/ja/latest/) from [docs/ja](./docs/ja/). Both editions are published on Read the Docs.

PyO3 docstrings in the Rust bindings supply the Python API Reference for `ommx`, `ommx.artifact`, and `ommx.experiment`. [pyo3-stub-gen](https://github.com/Jij-Inc/pyo3-stub-gen) writes the reference metadata and entry pages to [docs/api](./docs/api/), shared by both language builds. Sphinx AutoAPI reads the Python adapter and utility docstrings. The [reference index](./docs/api/index.rst) links both sets of pages.

### Build and open the documentation

```shell
task book_en
task book_ja
```
