set shell := ["pwsh", "-NoProfile", "-Command"]

fmt:
    cargo fmt --all
    pnpm fmt
    cd sdks/python; uv run ruff format .

lint:
    cargo clippy --workspace --all-targets -- -D warnings
    pnpm lint
    cd sdks/python; uv run ruff check .

test:
    cargo test --workspace
    pnpm test
    cd sdks/python; uv run pytest

build:
    cargo build --workspace
    pnpm build
    cd sdks/python; uv build
