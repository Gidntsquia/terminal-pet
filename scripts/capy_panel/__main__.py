"""The capybara drawing loop: build candidates, have judges score them, keep the best."""
import argparse
import random

from common import NAMES
from params import history, import_old
from loop import baseline, calibrate, cand, judge_round, preview, rejudge, status


def main():
    parser = argparse.ArgumentParser(
        prog="capy_panel.sh", description=__doc__,
        epilog="A set's score is its confirmed major faults over three judges; the lowest "
               "score of a round is kept when it beats the kept best.")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("calibrate", help="judge the two rejected sets; every judge must fail both")
    commands.add_parser("import", help="copy the old panel's rounds into results.tsv")
    commands.add_parser("baseline", help="score the kept best before the first round")
    history_cmd = commands.add_parser("history", help="the 20 best rows, or every row of ANIM")
    history_cmd.add_argument("anim", nargs="?", metavar="ANIM", choices=NAMES)
    cand_cmd = commands.add_parser(
        "cand", help="commit the working tree as candidate K on its own branch and capture it")
    cand_cmd.add_argument("k", type=int, choices=(1, 2, 3), metavar="K")
    cand_cmd.add_argument("fault", help="the fault the change answers")
    cand_cmd.add_argument("change", help="what was changed")
    commands.add_parser("judge-round", help="judge this round's candidates and keep or reset")
    commands.add_parser("status", help="the kept best, the round and the hours left")
    commands.add_parser("rejudge", help="one more draw of judges on the baseline and the kept best")
    commands.add_parser("preview", help="capture and build the strips without judging")
    args = parser.parse_args()
    rng = random.SystemRandom()
    if args.command == "calibrate":
        calibrate(rng)
    elif args.command == "import":
        import_old()
    elif args.command == "baseline":
        baseline(rng)
    elif args.command == "history":
        history(args.anim)
    elif args.command == "cand":
        cand(args.k, args.fault, args.change)
    elif args.command == "judge-round":
        judge_round(rng)
    elif args.command == "status":
        status()
    elif args.command == "rejudge":
        rejudge(rng)
    else:
        preview()


if __name__ == "__main__":
    main()
