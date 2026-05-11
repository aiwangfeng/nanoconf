---
description: Read and write nanobot JSON config files with nanoconf CLI
allowed-tools: Bash(nanoconf *)
---

# nanoconf skill

Use the `nanoconf` CLI to inspect and modify nanobot configuration files.

## Setup

Before using nanoconf, check whether the release binary exists. If not, build it:

```bash
ls /home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf 2>/dev/null || \
  cargo build --release --manifest-path /home/aiwangfeng/Workspace/nanoconf/Cargo.toml
```

The binary path is `/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf`. All examples below use this path directly.

## Default config path

`~/.nanobot/config.json`. If the user doesn't specify a config file, use `-c ~/.nanobot/config.json`.

## Path syntax

Paths use dot notation with optional array indices:

| Path | Meaning |
|------|---------|
| `agents.defaults.model` | Nested object traversal |
| `channels.telegram.token` | Nested under channels |
| `items[0]` | First element of array |
| `users[1].name` | Name field of second user |
| `matrix[0][1]` | Nested array indexing |
| `""` or empty | Root of the config |

## Commands

### get — read values

```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf get -c <config-file> <path>    # get specific key
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf get -c <config-file>            # dump entire config (omit path)
```

Output is pretty-printed JSON. Empty strings and null values are filtered from output.

### set — write values

Always use `--dry-run` first to preview, then run without it.

```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf set -c <config-file> --dry-run <path> <value>   # preview
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf set -c <config-file> <path> <value>              # apply
```

**Value type detection** — nanoconf auto-detects the type from the input string:

| Input | Result |
|-------|--------|
| `null` | JSON null |
| `true` / `false` | JSON boolean |
| `42`, `-1`, `0` | JSON number (integer) |
| `3.14`, `0.5` | JSON number (float) |
| anything else | JSON string |

To force a string value that would otherwise be parsed as a different type (e.g., the literal word "null" or "true"), there is no escape mechanism — the value must be set by editing the JSON file directly.

Intermediate keys are auto-created when they don't exist. For array indices, gaps are filled with `null`.

### list — enumerate keys

```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf list -c <config-file>             # all keys recursively (sorted)
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf list -c <config-file> <path>      # keys under a specific path
```

Returns a JSON array of dot-notation key paths. For arrays, returns stringified indices ("0", "1", …).

### diff — compare two config files

```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf diff <old-file> <new-file>
```

Produces unified diff output. Files must be different paths. Read-only — neither file is modified or locked.

### migrate — merge old values into a new template

```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf migrate --old <old-config> --new <new-template> --out <output>    # apply
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf migrate --old <old-config> --new <new-template> --dry-run         # preview only
```

Merges every key from `--old` into `--new`. Where keys overlap, old values win. Keys only in `--old` are ignored. Keys only in `--new` are preserved. The result is written to `--out` (required unless `--dry-run`). Source files are read without locking. Uses atomic write (temp file + rename) for the output.

## Common patterns

### Check current model
```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf get -c ~/.nanobot/config.json agents.defaults.model
```

### Change model (safe)
```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf set -c ~/.nanobot/config.json --dry-run agents.defaults.model "gemini/gemini-2.5-pro"
# review output, then:
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf set -c ~/.nanobot/config.json agents.defaults.model "gemini/gemini-2.5-pro"
```

### Explore available settings
```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf list -c ~/.nanobot/config.json
```

### Drill into a section
```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf list -c ~/.nanobot/config.json channels
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf get -c ~/.nanobot/config.json channels.telegram
```

### Set numeric/boolean values
```bash
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf set -c ~/.nanobot/config.json agents.defaults.maxTokens 16384
/home/aiwangfeng/Workspace/nanoconf/target/release/nanoconf set -c ~/.nanobot/config.json channels.sendProgress false
```

## Important behaviors

- **Atomic writes**: `set` and `migrate` write to a temp file then rename, so the config file is never left in a half-written state.
- **File locking**: Only `set` acquires an exclusive file lock. `get`, `list`, `diff`, and `migrate` (source reads) do not lock.
- **Empty config**: Listing or getting from a nonexistent config file returns an empty object `{}` rather than erroring.
- **Path traversal blocked**: Paths containing `..` or starting with `.` are rejected.
