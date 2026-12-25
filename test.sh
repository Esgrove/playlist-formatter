#!/bin/bash
set -eo pipefail

# Run every check and test: formatting, item order, prose, clippy, the unit, integration, CLI, property, and doc tests,
# and each cargo-fuzz target for a fixed time,
# through the xtask test group when the cli-tools xtask runner is installed,
# and otherwise one after another with cargo.

# Import common functions
DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=./common.sh
source "$DIR/common.sh"

USAGE="Usage: $0 [OPTIONS]

Run the xtask test group from xtask.toml: formatting, item order, prose, clippy, every test, and each cargo-fuzz target in fuzz/.
Without xtask in path, run the same checks one after another with cargo,
using cargo nextest for the tests when it is installed.
Fuzzing needs the nightly toolchain and cargo-fuzz, and is skipped with a notice when either is missing.

OPTIONS: All options are optional
    -h | --help
        Display these instructions.

    -c | --cases <COUNT>
        Number of cases for each property test, exported as PROPTEST_CASES. Defaults to the proptest default of 256.

    -C | --coverage
        Also write an HTML coverage report with cargo-llvm-cov to target/llvm-cov/html.

    -f | --fuzz
        Require fuzzing: fail instead of skipping when nightly or cargo-fuzz is missing.

    -l | --no-lint
        Skip clippy.

    -n | --no-fuzz
        Skip fuzzing.

    -t | --fuzz-time <SECONDS>
        Seconds to fuzz each target. Defaults to $FUZZ_SECONDS_DEFAULT.

    -v | --verbose
        Display commands being executed.
"

FUZZ_SECONDS_DEFAULT=30
FUZZ_SECONDS=$FUZZ_SECONDS_DEFAULT
FUZZ_REQUIRED=false
FUZZ=true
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
            -f | --fuzz)
                FUZZ_REQUIRED=true
                ;;
            -l | --no-lint)
                LINT=false
                XTASK_ARGS+=(--no-lint)
                ;;
            -n | --no-fuzz)
                FUZZ=false
                XTASK_ARGS+=(--no-fuzz)
                ;;
            -t | --fuzz-time)
                [[ "${2:-}" =~ ^[0-9]+$ ]] || print_usage_and_exit "$1 needs a whole number of seconds"
                FUZZ_SECONDS="$2"
                shift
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

# The desktop app supports only macOS and Windows, so Linux leaves it out.
PACKAGES=(--workspace)
if [ "$(uname -s)" = Linux ]; then
    PACKAGES+=(--exclude playlist-formatter-gui)
fi

# Run the checks and tests with cargo directly, for when xtask is not installed.
run_with_cargo() {
    run_command cargo fmt --all --check
    local tool
    for tool in rsorder slb; do
        if [ -z "$(command -v "$tool")" ]; then
            print_yellow "Skipping $tool: install it with ./setup-dev.sh"
        elif [ "$tool" = rsorder ]; then
            run_command rsorder --quiet --deny-warnings .
        else
            run_command slb --quiet .
        fi
    done
    if [ "$LINT" = true ]; then
        run_command cargo clippy --locked "${PACKAGES[@]}" --all-targets -- -Dwarnings
    fi
    if [ -n "$(command -v cargo-nextest)" ]; then
        run_command cargo nextest run --locked "${PACKAGES[@]}"
        run_command cargo test --locked "${PACKAGES[@]}" --doc
    else
        print_yellow "cargo-nextest not found, running the tests with cargo test"
        run_command cargo test --locked "${PACKAGES[@]}"
    fi
    if [ "$FUZZ" = true ]; then
        run_command bash fuzz.sh
    fi
}

# Write the HTML coverage report with cargo-llvm-cov through xtask or cargo.
run_coverage() {
    if [ -n "$(command -v xtask)" ]; then
        run_command xtask coverage
    else
        run_command cargo llvm-cov nextest --locked "${PACKAGES[@]}" --html
    fi
    print_green "Coverage report: $REPO_ROOT/target/llvm-cov/html/index.html"
}

parse_args "$@"
export FUZZ_SECONDS FUZZ_REQUIRED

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
