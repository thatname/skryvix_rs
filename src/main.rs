mod agent;
mod chat_streamer;
mod config;
mod tool;
mod tools;
mod subprocess_manager;

use clap::Parser;
use anyhow::Result;
use std::io::{self, Write};
use futures::StreamExt;
use std::sync::Arc;
use tools::{CmdTool, ReadFileTool, WriteFileTool, EditFileTool, PythonTool, AskTool};
use tools::{SpawnTool, StdinTool, StdoutTool, UiOutputTool, UiInputTool, KillTool};
use subprocess_manager::SubprocessManager;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Path to TOML config file
    #[arg(short, long, default_value = "config.toml")]
    config: String,

    /// Prompt string to pass to the agent (optional, if not provided will read from stdin)
    #[arg(short, long)]
    prompt: Option<String>,
}

async fn read_multiline_stdin() -> Result<String> {
    print!("Please enter the prompt (end with '@@@' on a new line): ");
    io::stdout().flush()?;

    let mut lines = Vec::new();
    let stdin = io::stdin();

    loop {
        let mut line = String::new();
        stdin.read_line(&mut line)?;
        
        if line.trim_end() == "@@@" {
            break;
        }
        
        lines.push(line);
    }

    Ok(lines.join(""))
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // Load config
    let config = config::Config::from_file(&args.config)?;
    let base_url = config.get_base_url()?;
    let api_key = config.get_api_key()?;
    let model = config.get_model();

    // Create chat streamer
    let chat_streamer = chat_streamer::ChatStreamer::new(base_url, api_key, model).await?;

    // Create subprocess manager
    let subprocess_manager = Arc::new(SubprocessManager::new());

    // Create tools (hard-coded)
    let tools: Vec<Arc<dyn tool::Tool>> = vec![
        Arc::new(CmdTool::default()),
        Arc::new(ReadFileTool::default()),
        Arc::new(WriteFileTool::default()),
        Arc::new(EditFileTool::default()),
        Arc::new(PythonTool::default()),
        Arc::new(AskTool::default()),
        Arc::new(SpawnTool::new(subprocess_manager.clone())),
        Arc::new(StdinTool::new(subprocess_manager.clone())),
        Arc::new(StdoutTool::new(subprocess_manager.clone())),
        Arc::new(UiOutputTool::default()),
        Arc::new(UiInputTool::default()),
        Arc::new(KillTool::new(subprocess_manager.clone())),
    ];

    // Create agent
    let agent = agent::Agent::new(chat_streamer, tools);

    // Get prompt
    let prompt = match args.prompt {
        Some(p) => p,
        None => read_multiline_stdin().await?,
    };

    // Run agent and stream output
    let mut stdout = io::stdout().lock();
    let mut stream = agent.run(&prompt).await;

    while let Some(chunk) = stream.next().await {
        write!(stdout, "{}", chunk)?;
        stdout.flush()?;
    }

    Ok(())
}