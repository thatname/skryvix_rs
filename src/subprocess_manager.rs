use std::collections::HashMap;
use std::sync::Arc;
use std::process::Stdio;
use tokio::sync::Mutex;
use tokio::process::{Child, ChildStdin, ChildStdout, ChildStderr};
use anyhow::Result;

/// Holds a subprocess and its stdin handle
pub struct Subprocess {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl Subprocess {
    pub fn new(child: Child, stdin: Option<ChildStdin>) -> Self {
        Self { child, stdin }
    }

    pub fn get_stdin(&mut self) -> &mut Option<ChildStdin> {
        &mut self.stdin
    }

    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
    }

    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.child.stderr.take()
    }

    pub async fn kill(&mut self) -> Result<()> {
        self.child.kill().await?;
        Ok(())
    }

    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }
}

/// Manages subprocesses by PID
pub struct SubprocessManager {
    processes: Arc<Mutex<HashMap<u32, Subprocess>>>,
}

impl SubprocessManager {
    pub fn new() -> Self {
        Self {
            processes: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Spawn a subprocess and return its PID
    pub async fn spawn(&self, command: &str, args: &[String]) -> Result<u32> {
        let mut cmd = tokio::process::Command::new(command);
        cmd.args(args);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        cmd.stdin(Stdio::piped());

        let mut child = cmd.spawn()?;
        let pid = child.id().ok_or_else(|| anyhow::anyhow!("Failed to get PID"))?;
        
        let stdin = child.stdin.take();
        let subprocess = Subprocess::new(child, stdin);

        let mut processes = self.processes.lock().await;
        processes.insert(pid, subprocess);

        Ok(pid)
    }

    /// Get subprocess by PID
    pub async fn get(&self, pid: u32) -> Option<Subprocess> {
        let mut processes = self.processes.lock().await;
        processes.remove(&pid)
    }

    /// Check if subprocess exists
    pub async fn contains(&self, pid: u32) -> bool {
        let processes = self.processes.lock().await;
        processes.contains_key(&pid)
    }

    /// Kill subprocess by PID
    pub async fn kill(&self, pid: u32) -> Result<()> {
        let mut processes = self.processes.lock().await;
        if let Some(mut subprocess) = processes.remove(&pid) {
            subprocess.kill().await?;
        }
        Ok(())
    }

    /// Write to subprocess stdin
    pub async fn write_stdin(&self, pid: u32, data: &[u8]) -> Result<()> {
        let mut processes = self.processes.lock().await;
        if let Some(subprocess) = processes.get_mut(&pid) {
            if let Some(stdin) = subprocess.get_stdin() {
                use tokio::io::AsyncWriteExt;
                stdin.write_all(data).await?;
                stdin.flush().await?;
            } else {
                return Err(anyhow::anyhow!("Subprocess stdin not available"));
            }
        } else {
            return Err(anyhow::anyhow!("Subprocess not found"));
        }
        Ok(())
    }

    /// Get command for a PID (for debugging)
    pub async fn list(&self) -> Vec<u32> {
        let processes = self.processes.lock().await;
        processes.keys().cloned().collect()
    }
}

impl Default for SubprocessManager {
    fn default() -> Self {
        Self::new()
    }
}