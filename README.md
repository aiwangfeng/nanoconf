# nanoconf

A CLI tool for managing nanobot JSON configuration files.

## Installation

```bash
cd nanoconf
cargo build --release
cp target/release/nanoconf ~/.local/bin/
```

## Usage

```bash
nanoconf [OPTIONS] <COMMAND>
```

### Options

- `-c, --config <FILE>` - Config file path (default: `~/.nanobot/config.json`)
- `-d, --dry-run` - Show what would be changed without writing
- `-h, --help` - Print help
- `-V, --version` - Print version

### Commands

#### get

Get a value at the specified path.

```bash
nanoconf get agents.defaults.model
# Output: "gemini/gemini-3.1-pro-preview"
```

#### set

Set a value at the specified path.

```bash
nanoconf set agents.defaults.model "gemini/gemini-2.5-pro"
# Output: Set agents.defaults.model in /path/to/config.json
```

Value types are auto-detected:
- `true`/`false` → boolean
- `null` → null
- Numbers (e.g., `123`, `0.5`) → number
- Everything else → string

#### list

List all keys recursively from root or a specified path.

```bash
nanoconf list
# Output:
# [
#   "agents",
#   "agents.defaults",
#   "agents.defaults.model",
#   ...
# ]
```

## Examples

```bash
# Get the current model
nanoconf get agents.defaults.model

# Change the model (dry-run first)
nanoconf --dry-run set agents.defaults.model "gemini/gemini-2.5-pro"
nanoconf set agents.defaults.model "gemini/gemini-2.5-pro"

# List all available configuration paths
nanoconf list

# List keys under a specific section
nanoconf list channels

# Get telegram configuration
nanoconf get channels.telegram

# Set a number value
nanoconf set agents.defaults.maxTokens 16384

# Set a boolean value
nanoconf set channels.sendProgress false

# Use a custom config file
nanoconf -c /path/to/custom/config.json get agents.defaults.model
```

## Configuration File

The tool works with JSON configuration files like `~/.nanobot/config.json`:

```json
{
  "agents": {
    "defaults": {
      "model": "gemini/gemini-3.1-pro-preview",
      "provider": "auto",
      "maxTokens": 8192
    }
  },
  "channels": {
    "telegram": {
      "enabled": true,
      "token": "..."
    }
  }
}
```

## Behavior

- **get**: Filters out keys with empty strings or null values
- **set**: Errors if the path doesn't exist (no auto-creation)
- **list**: Always lists all keys including empty/null ones, sorted alphabetically
- **dry-run**: Previews changes without modifying the file
