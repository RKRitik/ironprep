# IronPrep

IronPrep is a native desktop app for practicing backend engineering interviews. It brings coding problems, SQL exercises, and system design practice into one workspace built with Rust and GPUI.

## Screenshots

| Problem workspace | Problem tags |
| --- | --- |
| ![IronPrep problem workspace](docs/screenshots/workspace.png) | ![IronPrep problem tags](docs/screenshots/tags-expanded.png) |

## Features

- **Coding practice:** Solve problems in JavaScript or Java. Run test cases, review their results, and format code from the editor.
- **SQL practice:** Work against an in-memory SQLite database. Inspect the schema, compare query results with the reference, and review `EXPLAIN QUERY PLAN` output.
- **System design:** Answer multiple-choice questions and sketch architectures on a pan-and-zoom canvas.
- **Study tools:** Use hints, track solved problems, and revisit completed problems with spaced-repetition reminders.
- **External editors:** Open a problem's workspace folder in your editor. Saving a solution or query triggers a rerun in IronPrep.
- **Problem filters:** Search by title and filter by category, difficulty, tag, or review status.

## Download

Download a build for [Windows, Linux (x64), or macOS (Apple Silicon `.dmg`) from GitHub Releases](https://github.com/RKRitik/ironprep/releases).

The problem bank is included with the app and can be refreshed from the sidebar without installing a new app build.

## Releases

IronPrep uses Conventional Commits to prepare releases. A `fix:` commit bumps the patch version; a `feat:` commit bumps the minor version. A breaking change (marked with `!` or a `BREAKING CHANGE:` footer) also bumps the minor version while IronPrep is below `1.0.0`. Documentation and maintenance commits do not trigger a release.

When changes are ready, GitHub Actions opens or updates a release pull request with the version and changelog. Merging that pull request creates the GitHub Release and attaches the Windows, Linux, and macOS builds.

## Build from source

You will need the Rust stable toolchain. On Windows, use the MSVC toolchain and install the Windows SDK. Java problems require a JDK with `javac` available on `PATH`. JavaScript runs in the embedded Boa engine; Node.js can be used as a fallback.

Build and launch the app with:

```sh
cargo run -p prep-app
```

Create an optimized build with:

```sh
cargo build --release -p prep-app
```

On macOS, install full Xcode (not only Command Line Tools) and the Metal Toolchain before building:

```sh
sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -license accept
xcodebuild -downloadComponent MetalToolchain
```

On Linux, install the GPUI build dependencies first:

```sh
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  libxcb1-dev \
  libxkbcommon-dev \
  libxkbcommon-x11-dev \
  libwayland-dev \
  libvulkan-dev \
  libfontconfig1-dev \
  libasound2-dev \
  libssl-dev \
  pkg-config
```

## Files and problem content

The problem bank lives in `problems/` and is versioned with the repository. User work is stored in the operating system's local app data directory by default. IronPrep uses a `user_workspace/` folder next to the current directory or executable when running in portable mode. Set `IRONPREP_HOME` to use `<path>/problems` and `<path>/user_workspace`.

IronPrep looks for problem content in this order: an external `problems/` folder, a previously synced problem bank, then the copy bundled with the app. Use **Sync problems** in the sidebar to update the synced bank.

Problems are plain files, so new exercises can be contributed without changing Rust code. A problem folder contains a `meta.toml` and `prompt.md`, plus category-specific files such as `tests.json`, `setup.sql`, `solution.sql`, or canvas JSON. See [ARCHITECTURE.md](ARCHITECTURE.md) for the schemas and details.

```text
problems/
  dsa/<problem>/
  sql/<problem>/
  system-design/<problem>/
user_workspace/                 # local user data; not committed
```

## Project structure

- `crates/prep-core` loads problem files, manages user workspaces, watches for external edits, and runs or grades solutions.
- `crates/prep-app` contains the GPUI desktop interface.
- `problems/` contains the bundled, Git-native problem bank.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p prep-core
```

## License

IronPrep is licensed under the MIT License. See [LICENSE](LICENSE).
