#!/bin/bash
set -eo pipefail

# Run every check and test: formatting, clippy, the unit, integration, CLI, property, and doc tests,
# through the xtask test group when the cli-tools xtask runner is installed,
# and otherwise one after another with cargo.

# Import common functions
DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=./common.sh
source "$DIR/common.sh"

USAGE="Usage: $0 [OPTIONS]

Run the xtask test group from xtask.toml: formatting, clippy, and every test.
Without xtask in path, run the same checks one after another with cargo,
using cargo nextest for the tests when it is installed.

OPTIONS: All options are optional
    -h | --help
        Display these instructions.

    -c | --cases <COUNT>
        Number of cases for each property test, exported as PROPTEST_CASES. Defaults to the proptest default of 256.

    -C | --coverage
        Also write an HTML coverage report with cargo-llvm-cov to target/llvm-cov/html.

    -l | --no-lint
        Skip clippy.

    -v | --verbose
        Display commands being executed.
"

COVERAGE=false
LINT=true
XTASK_ARGS=()

# Parse the command line options into the global settings above.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                echo "$USAGE"
                exit 0
                ;;
            -c | --cases)
                [[ "${2:-}" =~ ^[0-9]+$ ]] || print_usage_and_exit "$1 needs a whole number of cases"
                export PROPTEST_CASES="$2"
                shift
                ;;
            -C | --coverage)
                COVERAGE=true
                ;;
            -l | --no-lint)
                LINT=false
                XTASK_ARGS+=(--no-lint)
                ;;
            -v | --verbose)
                set -x
                XTASK_ARGS+=(--verbose)
                ;;
            *)
                print_usage_and_exit "Unknown option: $1"
                ;;
        esac
        shift
    done
}

# Run the checks and tests with cargo directly, for when xtask is not installed.
run_with_cargo() {
    run_command cargo fmt --all --check
    if [ "$LINT" = true ]; then
        run_command cargo clippy --locked --all-targets -- -Dwarnings
    fi
    if [ -n "$(command -v cargo-nextest)" ]; then
        run_command cargo nextest run --locked
        run_command cargo test --locked --doc
    else
        print_yellow "cargo-nextest not found, running the tests with cargo test"
        run_command cargo test --locked
    fi
}

# Write the HTML coverage report with cargo-llvm-cov through xtask or cargo.
run_coverage() {
    if [ -n "$(command -v xtask)" ]; then
        run_command xtask coverage
    else
        run_command cargo llvm-cov nextest --locked --html
    fi
    print_green "Coverage report: $REPO_ROOT/target/llvm-cov/html/index.html"
}

parse_args "$@"

if [ -z "$(command -v cargo)" ]; then
    print_error_and_exit "Cargo not found in path. Maybe install rustup?"
fi

cd "$REPO_ROOT"

if [ -n "$(command -v xtask)" ]; then
    run_command xtask "${XTASK_ARGS[@]}" test
else
    print_yellow "xtask not found, running the checks with cargo"
    run_with_cargo
fi

if [ "$COVERAGE" = true ]; then
    run_coverage
fi

print_green "All tests passed"
