set shell := ["pwsh", "-NoProfile", "-Command"]

space:
    python -I -B scripts/cargo.py --check-space

fmt:
    cargo fmt --all
    pnpm fmt
    cd sdks/python; uv run ruff format .

lint:
    python -I -B scripts/cargo.py clippy --workspace --all-targets -- -D warnings
    pnpm lint
    cd sdks/python; uv run ruff check .

test:
    python -I -B scripts/cargo.py test --workspace
    pnpm test
    cd sdks/python; uv run pytest

build:
    python -I -B scripts/cargo.py build --workspace
    pnpm build
    cd sdks/python; uv build
