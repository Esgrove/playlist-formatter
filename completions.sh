#!/bin/bash
set -eo pipefail

# Install the playfmt shell completions for the shells of the current platform.

# Import common functions
DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=./common.sh
source "$DIR/common.sh"

USAGE="Usage: $0 [OPTIONS]

Install the playfmt shell completions with playfmt --completion <SHELL> --install.
Installs completions for the shells of the platform:
  - Windows: bash and powershell
  - macOS:   zsh
  - Linux:   zsh and bash

OPTIONS: All options are optional
    -h | --help
        Display these instructions.

    -s | --silent
        Only print the result summary.

    -v | --verbose
        Display commands being executed.
"

SILENT=false

# Parse the command line options.
parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -h | --help)
                echo "$USAGE"
                exit 0
                ;;
            -s | --silent)
                SILENT=true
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

# Print how to load the completions installed for the given shell.
print_shell_setup() {
    case "$1" in
        bash)
            print_yellow "Note: For bash completions, ensure your .bashrc sources files from ~/.bash_completion.d/"
            echo "Add to your .bashrc if not already present:"
            echo '  for file in ~/.bash_completion.d/*; do'
            echo "      [ -f \"\$file\" ] && source \"\$file\""
            echo '  done'
            ;;
        zsh)
            if [ -d "$HOME/.oh-my-zsh/custom/plugins" ]; then
                print_yellow "Note: oh-my-zsh detected. Add the plugin to your .zshrc plugins list:"
                echo "  plugins=(... $BINARY)"
            else
                print_yellow "Note: For zsh completions, ensure your .zshrc includes the completions directory in fpath:"
                echo "  fpath=(~/.zsh/completions \$fpath)"
                echo '  autoload -Uz compinit && compinit'
            fi
            ;;
        powershell)
            print_yellow "Note: PowerShell completions are installed to ~/Documents/PowerShell/completions/"
            echo "Add to your \$PROFILE if not already present:"
            echo "  Get-ChildItem \"\$HOME\Documents\PowerShell\completions\*.ps1\" | ForEach-Object { . \$_ }"
            ;;
    esac
}

parse_args "$@"

cd "$REPO_ROOT"

BINARY=$(get_rust_executable_name)
BINARY="${BINARY%.exe}"
if [ -z "$(command -v "$BINARY")" ]; then
    print_error_and_exit "$BINARY not found in path. Run install.sh first."
fi

case "$BASH_PLATFORM" in
    windows)
        SHELLS=(bash powershell)
        ;;
    mac)
        SHELLS=(zsh)
        ;;
    *)
        SHELLS=(zsh bash)
        ;;
esac

if [ "$SILENT" = false ]; then
    print_magenta "Installing $BINARY shell completions for: ${SHELLS[*]}"
fi

for shell in "${SHELLS[@]}"; do
    if [ "$SILENT" = true ]; then
        "$BINARY" --completion "$shell" --install > /dev/null
    else
        "$BINARY" --completion "$shell" --install
    fi
done

print_green "Installed ${#SHELLS[@]} shell completion(s) for $BINARY"

if [ "$SILENT" = false ]; then
    for shell in "${SHELLS[@]}"; do
        echo ""
        print_shell_setup "$shell"
    done
fi
