.PHONY: build run test lint fmt check clean

build:
	cargo build

run:
	@cargo run --quiet -- $(ARGS)

test:
	cargo test

lint:
	cargo fmt --all --check
	cargo clippy --all-targets -- -D warnings

fmt:
	cargo fmt --all

check: lint test

clean:
	cargo clean
