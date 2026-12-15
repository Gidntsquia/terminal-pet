# terminal-pet

Rust (crossterm + ratatui + rand 0.9). Bin `terminal-pet` (`--pet`, squid by default); `cli()` is in `src/lib.rs`.

## Layout

- `src/app.rs` is the shared state machine, `src/art.rs` has `Canvas` and the squid, `src/social.rs` and `src/link.rs` handle visits, `src/stats.rs` the session counters, `src/util.rs` the shared `hash`, `tri`, `shade`, `smooth`.
- Each other pet has a state file and a drawing file: `cat.rs`/`cat_art.rs`, `dog.rs`/`dog_art.rs`, `capybara.rs`/`capybara_art.rs`. A file with more than one subject has child modules in a folder of its name; tests sit in a sibling `tests.rs`.
- Non-squid pets implement the `Pet` trait in `src/pet.rs`. Engine code never matches `Kind::Cat`, `Kind::Dog` or `Kind::Capybara`. The squid stays off the trait.
- `src/capybara_frames.rs` is generated. Never edit it; change `scripts/capy_parts` and splice.
- To add a pet follow the wiki page `Adding-a-pet.md`.

## Rules

- The squid must stay byte-identical (golden test `solo_seed_matches_old_build`). Never touch the squid rng stream from another pet's code.
- Comments give a reason the code cannot show, nothing else: no history, no dates, no banners, at most 3% of a file's lines. `scripts/check.sh` counts them and fails above 0.
- Names say what a thing is today: no version, photo number or plan step in a name.
- No fill under the seated capybara's jaw in any colour without asking the owner first; he rejected it twice. `THROAT_FILL` stays `False`.
- Reviewers' wishes about the capybara's shape swing from one review to the next; check a reported fault against the reference photo `plans/r8/ref/standing_side.jpg` before following it.
- The same frames re-judged move by about 5 majors, so a kept score is a low draw; a candidate needs about 4 fewer to count as better.
- Commits: one change, imperative subject under 72 characters, the reason in the body.

## Commands

- Check: `scripts/check.sh` (the four counts, then `cargo test`, clippy with `-D warnings`, `cargo fmt --check`). Under 10 s on a warm build; prints its elapsed seconds last.
- Cargo is in `~/.cargo/bin`, already on PATH. Do not source `~/.cargo/env` and do not set `CARGO_HOME`: that file exports a `CARGO_HOME` with no registry plus `CARGO_NET_OFFLINE=true`, and cargo then stops with "no matching package named `crossterm` found". Outside `check.sh` run `env -u CARGO_HOME -u CARGO_NET_OFFLINE cargo ...`.
- `cargo test` builds optimized (`[profile.test]`). On the shared machine add `CARGO_BUILD_JOBS=2` if it is busy.
- Python: `plans/r8/venv/bin/python -I <script>`. With `-I` a script's own folder is not on `sys.path`.
- Splice: `plans/r8/venv/bin/python -I scripts/capy_parts splice` writes `src/capybara_frames.rs` (about 2 min; `preview DIR` writes PNGs; `-h` for help). Run `cargo test` after it.
- Capybara dumps: `DUMP=<dir> cargo test --lib dump_frames` and `CAPY_PANEL=<dir> cargo test --lib dump_panel` write every frame as ANSI text. `dump_panel` writes steps 2, 4 and 6 of a sit/stand/lie change.
- Pictures: `scripts/ansi2png.py IN.ansi OUT.png` renders `tmux capture-pane -e -p`; `scripts/capy_frames.py` turns dumps into strips; `scripts/capy_refsheet.py` builds the photo/frame sheet.
- Try it headlessly: `tmux -L x new-session -d -x 120 -y 40 ./target/release/terminal-pet --pet cat`, then `tmux -L x capture-pane -p`. Kill leftover `tmux -L` servers and remove dead sockets in `/tmp/tmux-$UID/`.
- Two pets together need a short `XDG_RUNTIME_DIR` (socket paths max about 100 characters).

## Capybara panel

- `scripts/capy_panel.sh <command>` runs `scripts/capy_panel` (calibrate, score the baseline, hand over a candidate with `cand K "<fault>" "<change>"`, judge the three; `-h` lists the commands). Its files are in `plans/r13/`; the older panel's in `plans/r12/`.
- Every command counts as a usage-guard launch, `status` and `history` included. To look, read `plans/r13/state.json` and `results.tsv` directly.
- `cand` does not splice: splice and run `cargo test` first. A candidate cannot be handed over twice.
- `cand` refuses a parameter within 5% of a value an earlier discarded candidate tried; the files it watches are `PARAM_FILES` in `scripts/capy_panel/common.py`.
- `scripts/capy_panel_report.py` rewrites `plans/r13/REPORT.md` and starts no judge.

## Visits

- Cats send `Msg::Mouse`, squids `Msg::Ink`, dogs `Msg::Bark`, capybaras `Msg::Splash`. Every pet implements `Pet::on_splash`.
- A guest in your scene is reacted to locally (`Guest.startle/splat`), since away pets ignore messages.
- Layout uses `Pet::stage` and `Pet::visit_scale`. Dog, cat and capybara panes share one feet row (3 + 68% of the rows).
- The footer and the `i` card are drawn by `art::frame()` on top of `render()`, so the squid golden hash is untouched.

## Docs

- Docs live in the GitHub wiki, cloned into gitignored `wiki/` (its own repo: commit and push from inside it, branch `master`; images in `wiki/images/`).
- What removed comments said about the code is in the wiki pages `Code-Notes-<folder>`; how the capybara's drawing was tuned is in `Capybara-Drawing-History`.
