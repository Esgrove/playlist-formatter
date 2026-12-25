#!/bin/bash
set -eo pipefail

# Build the desktop app as a macOS app bundle, and optionally install it.

APP_NAME="Playlist Formatter"
PACKAGE="playlist-formatter-gui"

USAGE="Usage: $0 [OPTIONS]

Build the desktop app as '$APP_NAME.app' with an ad hoc signature.
It runs on this computer, but macOS blocks it on others, since it is not notarized.

OPTIONS: All options are optional
    -h | --help
        Display these instructions.

    -i | --install
        Copy the app to /Applications, replacing an installed version.

    -v | --verbose
        Display commands being executed.
"

# Import common functions
DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=./common.sh
source "$DIR/common.sh"

INSTALL=false

# Parse the command line options.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                echo "$USAGE"
                exit 0
                ;;
            -i | --install)
                INSTALL=true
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

# Assemble and sign the app bundle at the given path from the release executable.
create_bundle() {
    local bundle="$1"
    local version
    version=$("target/release/$PACKAGE" --version | awk '{ print $2 }')
    rm -rf "$bundle"
    mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
    cp "target/release/$PACKAGE" "$bundle/Contents/MacOS/"
    cp assets/icon.icns "$bundle/Contents/Resources/"
    cp assets/Info.plist "$bundle/Contents/"
    plutil -replace CFBundleShortVersionString -string "$version" "$bundle/Contents/Info.plist"
    plutil -replace CFBundleVersion -string "$version" "$bundle/Contents/Info.plist"
    codesign --force --sign - "$bundle"
    codesign --verify --strict "$bundle"
}

parse_args "$@"

if [ "$BASH_PLATFORM" != mac ]; then
    print_error_and_exit "App bundles are only for macOS. Install the app with: cargo install --locked --path crates/gui"
fi

cd "$REPO_ROOT"

cargo build --locked --release --package "$PACKAGE"

app="target/$APP_NAME.app"
create_bundle "$app"
print_green "Created $app"

if [ "$INSTALL" = true ]; then
    installed="/Applications/$APP_NAME.app"
    rm -rf "$installed"
    ditto "$app" "$installed"
    print_green "Installed $installed"
fi
