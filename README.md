# timeblocks (tb)

Ask a [TimeBlocks](https://timeblocks.org) schedule whether it is on, and when it is next on. One small binary with no runtime and no time zone files to install.

The program is `timeblocks`, and `tb` is the same program under a short name. The examples use `tb`. The library is the crate `timeblocks-core`.

![tb show drawing the queries of a file](show.svg)

## Install

The [releases page](https://github.com/jweek/timeblocks-cli/releases) has an archive for Linux (x86_64 and ARM), macOS (Apple and Intel) and Windows, each with `timeblocks`, `tb` and `tbjob`. On Linux and macOS, `tb` is a link to `timeblocks`.

```
tar xzf timeblocks-*.tar.gz
sudo cp -P timeblocks-*/timeblocks timeblocks-*/tb timeblocks-*/tbjob /usr/local/bin/
```

The macOS programs are not signed. If macOS refuses to open one that a browser downloaded, run `xattr -d com.apple.quarantine timeblocks tbjob`.

## Build

```
cargo build --release          # target/release/timeblocks, tb and tbjob
cargo install --path tb        # install timeblocks and tb
cargo install --path job       # install tbjob
```

On Linux, install the manual page too (`cargo install` does not), for `man tb` and `man timeblocks`:

```
sudo install -Dm644 -t /usr/local/share/man/man1 man/tb.1 man/timeblocks.1 man/tbjob.1
```

## Commands

```
tb check   'DW(mon-fri) AND H(9-17)'                 # prints on or off; exit 0 on, 1 off, 2 error
tb next    'DW(fri) AND RDM(1-7)' --at 2026/12/22    # the next second it is on
tb prev    'M(nov) AND DW(thu) AND DM(22-28)'        # the last second it was on
tb explain 'DW(mon) OR DW(tue) AND H(9-17)'          # every operation in parentheses
tb spans    'DW(mon-fri) AND H(9-17)' -n 3            # the next three stretches it is on, start to end
tb sum     'DW(mon-fri) AND H(9-17)' --from 2026/12/21 --to 2026/12/28   # 1d 16h
tb show '@office: DW(mon-fri) AND H(9-17) @oncall: DW(sat,sun)' -i 2h -w 84
tb show -f team.tb                                   # the primary query of a tb file
tb show -f team.tb --watch                           # draw again whenever the file is saved
tb show --all -f team.tb                             # every query of it
tb check -f team.tb                                  # any command with -f and no schedule uses the primary
tb lint -f team.tb                                   # what is wrong with a tb file
tb show -f team.tb --all --format html > week.html   # a drawing as HTML; cal too
tb cal -f team.tb --all --view week --format utf8    # in coloured squares, to paste into a message
tb keys '@office' -f team.tb                         # the property keys of a query
tb get  '@office.label' -f team.tb                   # a value; exit 1 if it is not set
tb set  '@office.color' '#F59E0B' -f team.tb         # write one into the file
tb completions bash                                  # also zsh, fish and powershell
```

| Option | Meaning |
|---|---|
| `--tz <zone>` | An IANA zone such as `America/Chicago`. Default: the file's `@.zone`, then `$TB_TZ`, then the machine's (UTC if the machine's zone has no name). |
| `--from <time>`, `--at <time>` | The start, as one option with two names. A date, a time or both, in the zone, as the start of an `R` block is written: `2026/12/24`, `9:30`, `2026/12/24 9:30:15`, `12/24`, `2026/12`. Default: now, or today 00:00 for `show` and `bits`. `check` asks about the finest part written, zeros included: a day for a date, a month for `2026/12`, an hour for `9`, a minute for `9:00`, a second for `9:00:00`. |
| `--format <f>` | `json`: `check`, `next`, `prev`, `spans`, `sum`, `bits`, `keys` and `get` print one JSON object. `html` or `utf8`: how `show` and `cal` draw. `bits` also has `01` and `hex`. |
| `-n <count>`, `--back` | `spans`: how many (default 5, up to 10000), and `--back` for the last ones before `--from`. A span is `start to end`, where `end` is the first second it is off again; `...` is a side that goes past the window (`-d` or `--to`, default 5 years). |
| `-u <interval>` | `sum`, which needs `--from` and `-d` or `--to`: it prints the time the schedule is on, in seconds that really pass. With `-u 1d` it counts the ticks of that length in which the schedule is ever on: `5 of 7`. |
| `-f <file>` | A tb file. `@handle` as a schedule is the query of that name. See below. |
| `-q`, `--quiet` | Print nothing from `check`, `next`, `prev`, `spans`, `sum` and `bits`; the exit code is the answer. |
| `-d`, `--duration <duration>` | The length of the window, in `y`, `m`, `w`, `d`, `h`, `n` (minute) and `s` terms: `90n`, `1y + 6m`. `check` asks if the schedule is on at any moment of it (default: the finest part of `--from`); `next`, `prev` and `spans` look no further (default 5 years). |
| `--to <time>` | The other end of the window, written as `--from` and not included, instead of `-d`. `prev` and `spans --back` look back, so it is earlier than the start. |
| `-i`/`--interval`, `-w`/`--width`, `--color` | `show`: the length of a column (an interval; default the shortest that fits a week), the number of columns (default `$COLUMNS`, else 100, less the labels), and `always`, `never` or `auto`. With `-d` or `--to` the drawing covers the window, and `-i` or `-w` may go with it, not both. |

`next` and `prev` print `YYYY/M/D hh:mm:ss` in the zone, which is a valid `--from`. They look five years out, or as far as `-d` says, and exit 1 if the schedule is not on in that time. A schedule of `-` is read from standard input. Errors go to standard error, as `timeblocks` words them.

Time ranges leave out their end, so `T(9-17)` is off at exactly 17:00:00. Check a minute inside the span, not on its edge. The language is on the [syntax page](https://timeblocks.org/docs/syntax).

## tb files

A text file of named queries, read with `-f`. The syntax (headers, `@handle.key` metadata, `@.key` settings, references) is in [Extended Syntax](https://timeblocks.org/docs/extended-syntax).

```
@office:
dw(mon-fri) and h(9-17)    // blank lines and comments inside a query mean nothing

@weekend:
dw(sat-sun)
@weekend.label: Days off
@weekend.color: #FF8800
```

`tb check '@office' -f team.tb` and every other command accept `@handle` (no colon) to use a query. Quote it: PowerShell reads a bare `@handle` as splatting, and `tb` then sees no schedule at all. With `-f` and no schedule a command uses the primary query: the one `@.primary: @handle` names (a line of its own, like metadata), else the first. `tb show -f team.tb` draws it (or the file's `@.subset`), `--all` draws every query, each named by its `label` (else its name), in the colour set. `tb lint -f team.tb` reports mistakes: a missing expression, a name defined twice, a syntax error, metadata for a name that does not exist. `show` reads its arguments as file text joined to the `-f` file: `tb show '@work: DW(mon-fri) AND T(9-17) @beep: h(10) AND n(0-20) AND @work'`.

The file can set the defaults of `show` with `@.interval: 2h`, `@.x-width: 84` and `@.subset: @office @oncall` (the queries to work on), and `@.zone: America/Chicago` (the time zone: `--tz` beats it, and it beats `$TB_TZ` and the machine's), each on a line of its own; `-i`, `-w` and `--subset '@a @b'` override them. Every command takes its queries the same way. The source is `-f` plus any arguments (inline queries). The subset is the part of it a command works on: `--subset` or an argument of only handles (`@a`, `@a@b`, `@a @b`); `--all` is the whole source; else the inline queries, `@.subset`, then the primary. `show`, `explain` and `check` give one row or line for each query of the subset; `next`, `prev`, `spans` and `sum` use them joined by OR. `bits` prints the bits of a window, a line of `handle`, `label` and `bits` (tab separated) for each query of the subset; it takes `--from`, `-i` (default 1h), `-d` (default 1w), `--format 01|hex|json`. `bits` sizes its window by `-d`, a duration that may have months and years (`1y`, `1y + 6m`; default `@.duration`, else 1w), and `-i` may be whole months and years (`1m`, `1y`). In `bits`, a `--from` day or a window end that does not exist gives no ticks. Each method refuses the options it does not use. `describe` writes each query of the subset in short English (`Mon–Fri 9–17 except 12–13`, as the Node `describe()`). `spans --each` lists the spans of each query on its own, labelled (`--format json`: `queries`, each with `handle`, `label`, `spans`). On a terminal, `show --watch` takes keys: `h`/`a`/left and `l`/`d`/right scroll by 5 ticks (shift with the left or right arrow moves a page), `k`/`w`/up and `j`/`s`/down zoom the tick through 1m, 5m, 15m, 30m, 1h, 3h, 6h, 12h, 1d and 1w around the centre, `t` or Home go back to the window the command line gave, `q` or Ctrl-C quit. `show --watch` also draws again whenever the time reaches the next column.

`--watch` works with or without a file: it draws again as time passes and takes the keys. `tb show -f team.tb --watch` also draws again when the file changes, so you can edit it in another terminal; a mistake keeps the last good drawing and prints the error under it. Ctrl-C ends it.

`cal` draws a day, week, month or year (`--view`, default month; `--from` is a date it holds; `--week-start sun`) as a calendar; with `-d` or `--to`, every period of the view that the window touches. Each cell is coloured by blending the colours of the queries by how much of the cell they cover, and the legend names them; with no colour a covered day or hour gets `*`. `cal --watch` takes `h`/`l` (or arrows) to move a day, week, month or year, `k`/`j` to change the view, `t` to reset, `q` to quit. 

`show` draws one row per schedule in 24-bit colour. A column is on if the schedule is on at any moment of it. The window starts at a clean multiple of the column length, so it can begin before `--from`. Output that is not a terminal, or `NO_COLOR`, gives plain `#` and `.`.

## Properties

`keys`, `get` and `set` read and write the `@name.key` and `@.key` lines of a file, the same three calls as the Node `keys`, `value` and `setValue`. `@.` is the set, and names and keys ignore case.

- `tb keys --all --format json -f team.tb` prints every query with its properties.
- `get` exits 1 and prints nothing when the key is not set; an unknown query or a bad name exits 2. `get` and `keys` also read text given after the property.
- `set` needs `-f`. It changes the last line that sets the property, or adds one line, and leaves the rest of the file as it was. A word `--` ends the options, for a value that starts with a dash.

## From cron

Cron does the coarse timing and `tb` decides what cron cannot say:

```
0 17 * * 5   tb check -q 'RDM(1-7)' && /usr/local/bin/month-end   # the last Friday
30 9 * * *   tb check -q 'NOT D(12/25, 1/1, 7/4)' && /usr/local/bin/daily
```

## tbjob

A scheduler that runs commands when the schedules of a tb file turn on and off: hooks, placeholders and recovery are in [timeblocks.org/docs/tbjob](https://timeblocks.org/docs/tbjob) and `man tbjob`.

```
cargo install --path job
tbjob -f jobs.tb --dry-run -d 1w     # what would run
tbjob -f jobs.tb                     # run in the foreground
```

On Linux, keep it running with a systemd unit, `~/.config/systemd/user/tbjob.service`:

```ini
[Unit]
Description=tbjob

[Service]
ExecStart=%h/.cargo/bin/tbjob -f %h/jobs.tb
Restart=on-failure
RestartPreventExitStatus=2
# let tbjob end its commands itself, and give it time to
KillMode=mixed
TimeoutStopSec=30

[Install]
WantedBy=default.target
```

```
systemctl --user enable --now tbjob
loginctl enable-linger     # to run while logged out
```

## Tests

`cargo test` runs the shared conformance file, `conformance/cases.json`, against the Rust core, and the commands and the file reader. The JavaScript library is checked against the same file.
