#!/bin/bash
# The old name of build-launcher.sh, kept for the commands and scripts that use it.
exec "$(dirname "$(readlink -f "$0")")/build-launcher.sh" "$@"
