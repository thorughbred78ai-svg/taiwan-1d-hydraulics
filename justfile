# Unified task runner. Recipes detect the project type at runtime.
# Requires: just (https://github.com/casey/just)

# List available recipes
default:
    @{{ just_executable() }} --list

# Type-check / compile-check the project
check:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        cargo check
    elif [ -f package.json ]; then
        npm run --if-present check
    elif [ -f pyproject.toml ] || [ -f requirements.txt ]; then
        python3 -m compileall -q -x 'node_modules|target|\.venv' .
    else
        echo "check: no Cargo.toml, package.json, pyproject.toml or requirements.txt found; nothing to do."
    fi

# Run tests
test:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        cargo test
    elif [ -f package.json ]; then
        npm run --if-present test
    elif [ -f pyproject.toml ] || [ -f requirements.txt ]; then
        if command -v pytest >/dev/null 2>&1 && [ -d tests ]; then
            pytest
        else
            echo "test: pytest or tests/ not available; nothing to run."
        fi
    else
        echo "test: no recognized project file found; nothing to do."
    fi

# Build the project (release build for Rust)
build:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        cargo build --release
    elif [ -f package.json ]; then
        npm run --if-present build
    elif [ -f pyproject.toml ]; then
        if python3 -c "import build" >/dev/null 2>&1; then
            python3 -m build
        else
            echo "build: python 'build' module not installed; nothing to do."
        fi
    else
        echo "build: no recognized project file found; nothing to do."
    fi

# Format code (Rust and TOML when the tools are available)
fmt:
    #!/usr/bin/env bash
    set -euo pipefail
    did=0
    if [ -f Cargo.toml ] && command -v cargo >/dev/null 2>&1; then
        cargo fmt
        did=1
    fi
    if [ -f package.json ]; then
        npm run --if-present format
        did=1
    fi
    taplo_bin="$(command -v taplo || true)"
    [ -z "$taplo_bin" ] && [ -x "$HOME/.local/bin/taplo" ] && taplo_bin="$HOME/.local/bin/taplo"
    if [ -n "$taplo_bin" ]; then
        mapfile -t toml_files < <(git ls-files '*.toml' 2>/dev/null || true)
        if [ "${#toml_files[@]}" -gt 0 ]; then
            "$taplo_bin" fmt "${toml_files[@]}"
            did=1
        fi
    fi
    [ "$did" -eq 1 ] || echo "fmt: no formatter available for this project; nothing to do."

# Lint: spelling (typos) and TOML formatting (taplo), when available
lint:
    #!/usr/bin/env bash
    set -euo pipefail
    typos_bin="$(command -v typos || true)"
    [ -z "$typos_bin" ] && [ -x "$HOME/.local/bin/typos" ] && typos_bin="$HOME/.local/bin/typos"
    if [ -n "$typos_bin" ]; then
        "$typos_bin"
    else
        echo "lint: typos not installed; skipping spelling check."
    fi
    taplo_bin="$(command -v taplo || true)"
    [ -z "$taplo_bin" ] && [ -x "$HOME/.local/bin/taplo" ] && taplo_bin="$HOME/.local/bin/taplo"
    mapfile -t toml_files < <(git ls-files '*.toml' 2>/dev/null || true)
    if [ -n "$taplo_bin" ] && [ "${#toml_files[@]}" -gt 0 ]; then
        "$taplo_bin" fmt --check "${toml_files[@]}"
    else
        echo "lint: taplo not installed or no tracked TOML files; skipping TOML check."
    fi

# Audit dependencies for known vulnerabilities, when a tool is available
audit:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        if cargo audit --version >/dev/null 2>&1; then
            cargo audit
        else
            echo "audit: cargo-audit not installed; skipping."
        fi
    elif [ -f package.json ]; then
        npm audit --audit-level=high
    elif [ -f pyproject.toml ] || [ -f requirements.txt ]; then
        if command -v pip-audit >/dev/null 2>&1; then
            pip-audit
        else
            echo "audit: pip-audit not installed; skipping."
        fi
    else
        echo "audit: no recognized project file found; nothing to do."
    fi

# Show sccache statistics (local Rust build cache), when available
cache-stats:
    #!/usr/bin/env bash
    set -euo pipefail
    sccache_bin="$(command -v sccache || true)"
    [ -z "$sccache_bin" ] && [ -x "$HOME/.local/bin/sccache" ] && sccache_bin="$HOME/.local/bin/sccache"
    if [ -n "$sccache_bin" ]; then
        "$sccache_bin" --show-stats
    else
        echo "cache-stats: sccache not installed; nothing to show."
    fi
