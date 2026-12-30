# Build and verify within this checkout, including linked worktrees.
export CARGO_TARGET_DIR := justfile_directory() / "target"

default:
    @just --list

check:
    cargo check --locked

lint:
    cargo clippy --locked --tests

test:
    env -u APEX_OLD_SAVE cargo test --locked
    python3 tools/test_shoot.py

compatibility:
    env -u APEX_OLD_SAVE cargo test --locked -- compatibility saves_from_before_the_visitors a_career_survives_a_round_trip a_damaged_save a_seed_always_gives_the_same_drift

audit:
    cargo audit --no-fetch --target-os macos --target-arch aarch64

release:
    cargo build --locked --release

scenarios: release
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 100 ui-learn
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 110 ui-pad
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 110 ui-keys
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 88 ui-tour
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 60 ui-wreck

benchmark: release
    APEX_BIN=./target/release/apex APEX_METER=1 APEX_SIZE=2560x1440 APEX_SCALE=1 tools/shoot.sh 20 ui-flight ui-fight

verify: check lint test

verify-full: verify audit scenarios

check-local: check
clippy-local: lint
lint-local: lint
test-local: test
compatibility-local: compatibility
audit-local: audit
scenarios-local: scenarios
benchmark-local: benchmark
verify-local: verify
verify-full-local: verify-full
