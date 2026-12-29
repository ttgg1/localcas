"""Placeholder localcas Julia manifest proxy worker.

Task 1 registers the canonical Julia manifest and its embedded script path.
This placeholder is intentionally not a working JSON-lines proxy: the
persistent stdlib proxy and generated Julia driver are implemented by the
following task before the Julia integration tests are enabled.
"""

import sys


def main() -> int:
    sys.stderr.write("localcas Julia proxy worker is not implemented yet\n")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
