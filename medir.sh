#!/bin/bash
# The old name of measure.sh, kept for the commands and scripts that use it.
exec "$(dirname "$(readlink -f "$0")")/measure.sh" "$@"
