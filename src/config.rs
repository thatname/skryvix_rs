use serde::Deserialize;
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model: Option<String>,
}

impl Config {
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path_ref = path.as_ref();
        
        // Try to read from the specified path first
        match std::fs::read_to_string(path_ref) {
            Ok(content) => {
                let config: Config = toml::from_str(&content)
                    .with_context(|| format!("Failed to parse config file: {}", path_ref.display()))?;
                eprintln!("Using config file: {}", path_ref.display());
                Ok(config)
            }
            Err(e) => {
                // If file not found, try fallback path relative to executable
                if e.kind() == std::io::ErrorKind::NotFound {
                    if let Ok((fallback_config, fallback_path)) = Self::try_fallback_config() {
                        eprintln!("Using config file: {}", fallback_path.display());
                        return Ok(fallback_config);
                    }
                }
                Err(e).with_context(|| format!("Failed to read config file: {}", path_ref.display()))
            }
        }
    }

    fn try_fallback_config() -> Result<(Self, PathBuf)> {
        let exe_path = std::env::current_exe()
            .context("Failed to get executable path")?;
        
        let exe_dir = exe_path.parent()
            .context("Failed to get executable directory")?;
        
        let fallback_path = exe_dir.join("../../config.toml");
        
        if !fallback_path.exists() {
            return Err(anyhow::anyhow!("Fallback config file not found: {}", fallback_path.display()));
        }
        
        let content = std::fs::read_to_string(&fallback_path)
            .with_context(|| format!("Failed to read fallback config file: {}", fallback_path.display()))?;
        
        let config: Config = toml::from_str(&content)
            .with_context(|| format!("Failed to parse fallback config file: {}", fallback_path.display()))?;
        
        Ok((config, fallback_path))
    }

    pub fn get_base_url(&self) -> Result<String> {
        self.base_url.clone()
            .ok_or_else(|| anyhow::anyhow!("base_url not configured"))
    }

    pub fn get_api_key(&self) -> Result<String> {
        self.api_key.clone()
            .ok_or_else(|| anyhow::anyhow!("api_key not configured"))
    }

    pub fn get_model(&self) -> String {
        self.model.clone().unwrap_or_else(|| "gpt-4".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_from_toml() {
        let toml_content = r#"
            base_url = "https://api.openai.com/v1"
            api_key = "sk-test123"
            model = "gpt-4"
        "#;

        let config: Config = toml::from_str(toml_content).unwrap();
        assert_eq!(config.base_url, Some("https://api.openai.com/v1".to_string()));
        assert_eq!(config.api_key, Some("sk-test123".to_string()));
        assert_eq!(config.model, Some("gpt-4".to_string()));
    }
}