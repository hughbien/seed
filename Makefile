.PHONY: build release install run test lint fmt md-lint md-fmt check clean

build:
	cargo build

release:
	cargo build --release

install: release
	@mkdir -p "$${INSTALL_DIR:?Set INSTALL_DIR to the destination directory}"
	cp "$${CARGO_TARGET_DIR:-target}/release/seed" "$$INSTALL_DIR/"

run:
	@cargo run --quiet -- $(ARGS)

test:
	cargo test

lint:
	cargo fmt --all --check
	cargo clippy --all-targets -- -D warnings

fmt:
	cargo fmt --all

md-lint:
	rumdl check

md-fmt:
	rumdl check --fix

check: lint test

clean:
	cargo clean
