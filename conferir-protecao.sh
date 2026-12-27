#!/bin/bash
# The old name of check-protection.sh, kept for the commands and scripts that use it.
exec "$(dirname "$(readlink -f "$0")")/check-protection.sh" "$@"
