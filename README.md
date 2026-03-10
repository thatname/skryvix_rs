# Skryvix RS

A Rust rewrite of the Skryvix coding agent with minimal functionality - agent CLI and tools.

## Features

- **Simple TOML Configuration**: Only requires `base_url`, `api_key`, and `model`
- **Hard-coded Tools**: No dynamic tool loading, tools are compiled in
- **Agent CLI**: Command-line interface for running the coding agent
- **Streaming Responses**: Real-time streaming from LLM APIs
- **OpenAI-Compatible**: Works with OpenAI, Ollama, and other OpenAI-compatible APIs

## Tools

The following tools are implemented:

1. **cmd/bash** - Execute shell commands
2. **read_file** - Read file contents
3. **write_file** - Write content to files
4. **edit_file** - Edit files with SEARCH/REPLACE blocks
5. **python** - Interactive Python shell

## Configuration

Create a `config.toml` file based on `config.toml.example`:

```toml
base_url = "https://api.openai.com/v1"
api_key = "your-api-key-here"
model = "gpt-4"
```

### Example Configurations

**OpenAI:**
```toml
base_url = "https://api.openai.com/v1"
api_key = "sk-..."
model = "gpt-4"
```

**Ollama (Local):**
```toml
base_url = "http://localhost:11434/v1"
api_key = "ollama"  # can be any string
model = "llama2"
```

**OpenRouter:**
```toml
base_url = "https://openrouter.ai/api/v1"
api_key = "sk-or-..."
model = "anthropic/claude-2"
```

## Usage

### Build

```bash
cd skryvix_rs
cargo build --release
```

### Run

```bash
cargo run --release -- --config config.toml
```

### With Prompt

```bash
cargo run --release -- --config config.toml --prompt "Write a hello world program in Rust"
```

### With Working Directory

```bash
cargo run --release -- --config config.toml --work-dir /path/to/project
```

### Interactive Mode

If no `--prompt` is provided, the agent will read from stdin until `@@@` is entered:

```bash
cargo run --release -- --config config.toml
```

Then type your task and end with `@@@` on a new line.

## Tool Calling Format

The LLM should invoke tools using this format:

``````tool_name
Tool arguments go here
``````

Example:
``````python
x = 1 + 1
print(x)
``````

## Project Structure

```
skryvix_rs/
├── Cargo.toml
├── config.toml.example
├── README.md
└── src/
    ├── main.rs           # CLI entry point
    ├── config.rs         # TOML config parsing
    ├── tool.rs           # Tool trait definition
    ├── agent.rs          # Agent orchestration logic
    ├── chat_streamer.rs  # LLM API communication
    └── tools/
        ├── mod.rs        # Tool module exports
        ├── cmd.rs        # Shell command execution
        ├── read_file.rs  # File reading
        ├── write_file.rs # File writing
        ├── edit_file.rs  # File editing (SEARCH/REPLACE)
        └── python.rs     # Python interpreter
```

## Dependencies

- `tokio` - Async runtime
- `async-openai` - OpenAI-compatible API client
- `serde` + `toml` - Configuration parsing
- `regex` - Pattern matching for tool calls
- `clap` - CLI argument parsing
- `async-trait` - Async trait support
- `futures` - Stream utilities

## Comparison with Python Version

This Rust implementation provides:
- **Performance**: Faster execution with compiled Rust
- **Type Safety**: Compile-time type checking
- **Memory Safety**: No concerns about memory leaks
- **Simplicity**: Hard-coded tools vs dynamic loading
- **Cross-platform**: Works on Windows, Linux, and macOS

## License

Same as the original Skryvix project.