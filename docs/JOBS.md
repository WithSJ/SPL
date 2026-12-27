# Job programs

An SPL23 root module with `init`, `ask` and `reply` instead of `main` can work
with files, other programs and HTTP. Its functions stay pure: `ask` returns the
next command as data, a fixed runtime carries it out, `reply` gets the result.

```text
module app
record S step i64 text text
init args = S.new 0 ""
ask s = if == S.step s 0 ["read" "in/names.txt"] if == S.step s 1 ["append" "out/log.txt" S.text s] []
reply s status answer = S.new if == status 0 + S.step s 1 2 text.join answer ""
```

- `init = STATE` or `init args = STATE`.
- `ask STATE = [text]`: one command, or `[]` to end with exit code 0.
- `reply STATE status answer = STATE`: `status` is 0 and `answer` the result, or
  `status` is an error and `answer` is `[message]`.

## Commands

| Command | Answer | Needs |
|---|---|---|
| `["print" t]`, `["error" t]` | `[]`; a line on stdout or stderr, at once | - |
| `["sleep" ms]` | `[]`; at most one hour | - |
| `["time"]` | `[ms]` since 1970, UTC | - |
| `["exit" code]` | ends the program, 0 to 125 | - |
| `["read" path]`, `["read_hex" path]` | `[content]`, as text or as hex | read |
| `["list" dir]` | the names in order, directories end with `/` | read |
| `["append" path t]` | `[]`; makes the file if needed | write |
| `["write" path t]`, `["write_hex" path hex]` | `[]`; only a new file | write |
| `["replace" path t]`, `["replace_hex" path hex]` | `[]`; readers see the old or the new content | write |
| `["run" seconds program arg ...]` | `[exit stdout stderr]` | run |
| `["http" seconds method url body name value ...]` | `[status body name value ...]`, names in lower case | net |
| `["tcp" seconds host:port hex]` | `[hex]`: sends the bytes, closes the sending side, returns all that comes back | net |
| `["udp" seconds host:port hex]` | `[hex]`: sends one datagram, returns the first one back | net |
| `["dns" host]` | the host's addresses, each once | net, any port of that host |
| `["accept" seconds host:port]` | `[method target body name value ...]`: waits for one HTTP/1.1 request, names in lower case; the connection stays open | listen |
| `["respond" status body name value ...]` | `[]`: answers the open request with Content-Length and closes it | an open request |

`append`, `write` and `replace` return after the data was synced to the disk, so a
journal line written before a step is there after a crash.

Statuses: 1 not allowed, 2 invalid argument, 3 not found, 4 exists already, 5 time
is over, 6 other failure, 7 over the `data` limit, 8 not UTF-8. A command with an
unknown name or a wrong number of words is a mistake in the program: exit 3.

## Permissions

A program says at the top what it may touch, one `allow` line each, after
`module`: `allow read DIR`, `allow write DIR`, `allow run PROGRAM`, `allow net
HOST:PORT`, `allow listen HOST:PORT` (one word each). At the first run at a terminal the user sees the
list and answers `Allow? [y/N]`; a yes is saved in `.spl/grants` for this exact
program, and a changed program is asked again. Without a terminal nothing is
granted, unless `--allow` flags are given, and those may never go beyond the
`allow` lines. Only the root module may have `allow` lines, so a package can
never ask for access. A program without `allow` lines works as below.

The operator allows each directory, program and address; a program cannot ask for more.

```text
build/app.exe --allow read=in --allow write=out --allow run=git --allow net=127.0.0.1:8080 --allow listen=127.0.0.1:8000 -- ARG
spl run app.s23 --allow read=in
```

Paths may be absolute, and may contain spaces and any script. `..` is refused and
links are followed before the check. `run` needs the exact name in the command. An
allowed program can do whatever its user can: allow a shell only if you mean that.

## Tests without side effects

With `--input replies.txt` nothing is carried out. Each command is printed as a line
of words split by tabs, and each reply is a line `STATUS<tab>answer<tab>...`, both
with `\\ \t \n \r` escapes. `print` and `error` take no reply. Project tests use it as `input`.

## Limits

- `http` speaks plain `http://` only and follows no redirects. For `https://`, allow
  and run `curl`.
- `run` stops the program itself when the time is over, not the programs it started.
- `read_hex` takes files up to half the `data` limit.

## A web server

`accept` binds the address the first time and keeps it, so a program serves one
request after another: `accept`, then `respond`, then `accept` again. A request
that is not HTTP/1.1, has a chunked body, or a body over the `data` limit or not
UTF-8 is answered 400 (or 413) for the program, which gets status 6, 7 or 8 and
has nothing to respond to. `enc/url` splits the target and its query.

```text
module app
allow listen 127.0.0.1:8000
record S open bool path text
init = S.new false ""
ask s = if S.open s ["respond" "200" text.concat "you asked for " S.path s "content-type" "text/plain"] ["accept" "3600" "127.0.0.1:8000"]
reply s status answer = if S.open s S.new false "" if == status 0 S.new true at answer 1 s
```
