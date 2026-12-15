"""Build the capybara's frames from its parts."""
import argparse

from render import write_previews
from emit import emit


def main():
    parser = argparse.ArgumentParser(
        prog="capy_parts", description=__doc__,
        epilog="Run from the repo root: plans/r8/venv/bin/python -I scripts/capy_parts splice")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("splice", help="write src/capybara_frames.rs (about 7 minutes)")
    preview_cmd = commands.add_parser("preview", help="write a PNG of each pose at 96x22")
    preview_cmd.add_argument("dir", metavar="DIR", help="folder the PNGs go to")
    preview_cmd.add_argument("names", nargs="*", help="only these poses (default: all)")
    args = parser.parse_args()
    if args.command == "splice":
        emit()
    else:
        write_previews(args.dir, args.names)


if __name__ == "__main__":
    main()
