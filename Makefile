.PHONY: test
test:
	cargo fmt --all --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked --all-targets
	python3 experiments/smoke.py
