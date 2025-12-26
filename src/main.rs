use clap::Parser;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;
use std::process::Command;

/// Struct to keep track of log state for incremental updates
#[derive(Debug)]
struct LogTracker {
    previous_logs: String,
    last_line_count: usize,
}

impl LogTracker {
    fn new() -> Self {
        LogTracker {
            previous_logs: String::new(),
            last_line_count: 0,
        }
    }

    /// Get only the new lines that haven't been seen before
    fn get_new_lines(&mut self, current_logs: &str) -> String {
        let current_lines: Vec<&str> = current_logs.lines().collect();
        let prev_lines: Vec<&str> = self.previous_logs.lines().collect();

        // Find the index where the new content starts
        let mut start_index = 0;

        // Compare line by line to find the first difference
        for (i, current_line) in current_lines.iter().enumerate() {
            if i < prev_lines.len() {
                if prev_lines[i] != *current_line {
                    // Found a difference, start from here
                    start_index = i;
                    break;
                }
            } else {
                // Current logs have more lines than previous
                start_index = i;
                break;
            }
        }

        // If all lines match up to the length of previous logs, start from there
        if start_index == 0 && current_lines.len() >= prev_lines.len() {
            start_index = prev_lines.len();
        }

        // Collect the new lines
        let new_lines: Vec<&str> = current_lines[start_index..].to_vec();
        let result = new_lines.join("\n");

        // Update the stored logs
        self.previous_logs = current_logs.to_string();
        self.last_line_count = current_lines.len();

        result
    }
}

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
#[command(name = "kaggle-log-streamer")]
struct Args {
    /// Kaggle notebook identifier in format owner/notebook
    #[arg(long, required = true)]
    notebook: String,

    /// Kaggle API token
    #[arg(long, required = true)]
    kaggle_token: String,

    /// Update interval in seconds (default: 5)
    #[arg(long, default_value_t = 5)]
    update_interval: u64,

    /// Accelerator type (cpu, gpu, tpu)
    #[arg(long)]
    accelerator: Option<Accelerator>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum Accelerator {
    #[serde(rename = "cpu")]
    Cpu,
    #[serde(rename = "gpu")]  // T4 x2
    Gpu,
    #[serde(rename = "tpu")]  // v5e-8
    Tpu,
}

impl std::str::FromStr for Accelerator {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "cpu" => Ok(Accelerator::Cpu),
            "gpu" => Ok(Accelerator::Gpu),
            "tpu" => Ok(Accelerator::Tpu),
            _ => Err(format!("Invalid accelerator: {}. Allowed values: cpu, gpu, tpu", s)),
        }
    }
}

impl Accelerator {
    /// Get the expected startup delay in seconds for each accelerator type
    fn startup_delay(&self) -> u64 {
        match self {
            Accelerator::Cpu => 30,   // Minimal startup delay
            Accelerator::Gpu => 120,  // T4 x2, longer cold start expected
            Accelerator::Tpu => 240,  // v5e-8, longest initialization window
        }
    }

    /// Get the timeout threshold in seconds for detecting hangs
    fn hang_timeout(&self) -> u64 {
        match self {
            Accelerator::Cpu => 300,  // 5 minutes for CPU
            Accelerator::Gpu => 600,  // 10 minutes for GPU (T4 x2)
            Accelerator::Tpu => 900,  // 15 minutes for TPU (v5e-8)
        }
    }
}

/// Bootstrap the Python virtual environment at the specified path
fn bootstrap_venv(venv_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    // Check if venv already exists
    if Path::new(venv_path).exists() {
        println!("Virtual environment already exists at: {}", venv_path);
        return Ok(());
    }

    println!("Creating virtual environment at: {}", venv_path);

    // Create the venv
    let output = Command::new("python3")
        .args(&["-m", "venv", venv_path])
        .output()?;

    if !output.status.success() {
        eprintln!("Failed to create virtual environment: {}", String::from_utf8_lossy(&output.stderr));
        return Err("Failed to create virtual environment".into());
    }

    println!("Virtual environment created successfully");

    // Upgrade pip in the new environment
    let pip_path = if cfg!(windows) {
        format!("{}\\Scripts\\pip", venv_path)
    } else {
        format!("{}/bin/pip", venv_path)
    };

    let output = Command::new(&pip_path)
        .args(&["install", "--upgrade", "pip"])
        .output()?;

    if !output.status.success() {
        eprintln!("Failed to upgrade pip: {}", String::from_utf8_lossy(&output.stderr));
        return Err("Failed to upgrade pip".into());
    }

    println!("Pip upgraded successfully");
    Ok(())
}

/// Install the Kaggle API package inside the virtual environment
fn install_kaggle_api(venv_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let pip_path = if cfg!(windows) {
        format!("{}\\Scripts\\pip", venv_path)
    } else {
        format!("{}/bin/pip", venv_path)
    };

    println!("Installing kaggle API in virtual environment...");

    let output = Command::new(&pip_path)
        .args(&["install", "kaggle"])
        .output()?;

    if !output.status.success() {
        eprintln!("Failed to install kaggle API: {}", String::from_utf8_lossy(&output.stderr));
        return Err("Failed to install kaggle API".into());
    }

    println!("Kaggle API installed successfully");
    Ok(())
}

/// Get the logs from the Kaggle notebook using the Kaggle API
async fn get_notebook_logs(
    notebook: &str,
    kaggle_token: &str,
    venv_path: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    // Set up environment variables for the Kaggle API
    let python_script = format!(r#"
import os
import tempfile
import json
from pathlib import Path

# Create a temporary kaggle.json file
config_data = {{
    "username": "{}",
    "key": "{}"
}}

# Create a temporary directory and config file
with tempfile.TemporaryDirectory() as temp_dir:
    config_path = Path(temp_dir) / 'kaggle.json'
    with open(config_path, 'w') as f:
        json.dump(config_data, f)

    # Set the KAGGLE_CONFIG_DIR environment variable
    os.environ['KAGGLE_CONFIG_DIR'] = temp_dir

    # Import and use the Kaggle API
    from kaggle import api

    # Get the status and output of the running kernel
    # Using kernels_status to check the status
    status = api.kernels_status('{}')
    print("Status: " + str(status))

    # Get the output of the kernel - this should provide the logs if available
    try:
        output = api.kernels_output('{}')
        print("Output: " + str(output))
    except Exception as e:
        print("Could not retrieve output: " + str(e))
"#,
        // Extract username from notebook (owner/notebook format)
        notebook.split('/').next().unwrap_or(""),
        kaggle_token,
        notebook,
        notebook
    );

    let python_path = if cfg!(windows) {
        format!("{}\\Scripts\\python", venv_path)
    } else {
        format!("{}/bin/python", venv_path)
    };

    let output = tokio::process::Command::new(&python_path)
        .arg("-c")
        .arg(&python_script)
        .output()
        .await?;

    if !output.status.success() {
        eprintln!("Failed to get notebook logs: {}", String::from_utf8_lossy(&output.stderr));
        return Err("Failed to get notebook logs".into());
    }

    let logs = String::from_utf8(output.stdout)?;
    Ok(logs)
}

#[tokio::main]
async fn main() {
    let args = Args::parse();

    // Validate notebook format (owner/notebook)
    if !args.notebook.contains('/') {
        eprintln!("Error: Notebook must be in format owner/notebook");
        std::process::exit(1);
    }

    // Define the internal venv path
    let venv_path = "/usr/local/bin/.kaggle-log-streamer_venv";

    // Bootstrap the Python virtual environment
    if let Err(e) = bootstrap_venv(venv_path) {
        eprintln!("Error bootstrapping Python venv: {}", e);
        std::process::exit(1);
    }

    // Install the kaggle API in the virtual environment
    if let Err(e) = install_kaggle_api(venv_path) {
        eprintln!("Error installing kaggle API: {}", e);
        std::process::exit(1);
    }

    println!("Notebook: {}", args.notebook);
    println!("Update interval: {} seconds", args.update_interval);
    if let Some(accelerator) = args.accelerator {
        println!("Accelerator: {:?}", accelerator);
        println!("Expected startup delay: {} seconds", accelerator.startup_delay());
        println!("Hang detection timeout: {} seconds", accelerator.hang_timeout());
    } else {
        println!("No accelerator specified, assuming CPU");
    }

    // Start polling for logs
    println!("Starting log polling...");

    // Initialize log tracker for incremental updates
    let mut log_tracker = LogTracker::new();
    let mut consecutive_empty_responses = 0;
    let max_empty_responses = 10; // Stop after 10 consecutive empty responses

    // Create regex for completion detection
    let completion_regex = Regex::new(r#"\[NbConvertApp\] Writing \d+ bytes to __results__\.html"#).unwrap();

    loop {
        match get_notebook_logs(&args.notebook, &args.kaggle_token, venv_path).await {
            Ok(logs) => {
                if logs.trim().is_empty() {
                    consecutive_empty_responses += 1;
                    if consecutive_empty_responses >= max_empty_responses {
                        println!("Reached maximum consecutive empty responses, stopping...");
                        break;
                    }
                } else {
                    consecutive_empty_responses = 0; // Reset counter on non-empty response

                    // Check if the completion signal is in the logs
                    if completion_regex.is_match(&logs) {
                        // Get only the new lines that we haven't seen before
                        let new_lines = log_tracker.get_new_lines(&logs);

                        if !new_lines.trim().is_empty() {
                            print!("{}", new_lines);
                            // Ensure output is flushed
                            io::Write::flush(&mut io::stdout()).unwrap();
                        }

                        println!("\nNotebook execution completed successfully!");
                        break; // Exit the loop when completion signal is detected
                    }

                    // Get only the new lines that we haven't seen before
                    let new_lines = log_tracker.get_new_lines(&logs);

                    if !new_lines.trim().is_empty() {
                        print!("{}", new_lines);
                        // Ensure output is flushed
                        io::Write::flush(&mut io::stdout()).unwrap();
                    }
                }
            }
            Err(e) => {
                eprintln!("Error getting logs: {}", e);
                // Continue polling despite errors
            }
        }

        // Wait for the specified update interval before the next poll
        tokio::time::sleep(tokio::time::Duration::from_secs(args.update_interval)).await;
    }

    println!("Log polling completed.");
}
