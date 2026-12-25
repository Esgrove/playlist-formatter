#!/bin/bash
set -eo pipefail

# Build the playfmt release binary and move it to the repository root.

USAGE="Usage: $0 [OPTIONS]

Build the playfmt release binary and move it to the repository root.

OPTIONS: All options are optional
    -h | --help       Display these instructions.
    -v | --verbose    Display commands being executed.
"

# Import common functions
DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=./common.sh
source "$DIR/common.sh"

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

cargo build --locked --release --package playfmt

executable=$(get_cli_executable_name)
echo "executable: $executable"
rm -f "$executable"
mv ./target/release/"$executable" "$executable"
./"$executable" --version
./"$executable" -h || :
