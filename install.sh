#!/bin/bash
set -eo pipefail

# Install playfmt to the Cargo bin directory with cargo install, and its shell completions.

# Import common functions
DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=./common.sh
source "$DIR/common.sh"

USAGE="Usage: $0 [OPTIONS]

Install playfmt to the Cargo bin directory with cargo install --locked,
and install its shell completions with completions.sh.

OPTIONS: All options are optional
    -h | --help
        Display these instructions.

    -v | --verbose
        Display commands being executed.
"

# Parse the command line options.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                echo "$USAGE"
                exit 0
                ;;
            -v | --verbose)
                set -x
                ;;
            *)
                print_usage_and_exit "Unknown option: $1"
                ;;
        esac
        shift
    done
}

parse_args "$@"

if [ -z "$(command -v cargo)" ]; then
    print_error_and_exit "Cargo not found in path. Maybe install rustup?"
fi

cd "$REPO_ROOT"

cargo install --locked --path "$REPO_ROOT/crates/cli"

executable=$(get_cli_executable_name)
if [ -z "$(command -v "$executable")" ]; then
    print_error_and_exit "Binary $executable not found. Is the Cargo install directory in path?"
fi
echo "$("$executable" --version) from $(command -v "$executable")"

"$REPO_ROOT/completions.sh" --silent
