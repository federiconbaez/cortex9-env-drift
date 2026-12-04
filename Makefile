.PHONY: all fmt lint hex test demo
BIN := target/release/env-drift

all: lint test demo

fmt:
	cargo fmt --all -- --check

hex:
	scripts/check-hexagonal.sh

lint: fmt hex
	cargo clippy --all-targets -- -D warnings

test:
	cargo test --release

demo:
	cargo build --release --quiet
	@echo "== fixture políglota (Rust, Go, Python, TS, shell + .env.example, compose, workflows)"
	@$(BIN) tests/fixtures/polyglot; rc=$$?; echo "código de salida: $$rc (2 = faltan variables)"; test $$rc -eq 2
	@echo "== el propio repo (sin señuelos de fixtures)"
	$(BIN) src
