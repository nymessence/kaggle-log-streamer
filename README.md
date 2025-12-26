# kaggle-log-streamer

A command-line tool that streams Kaggle notebook logs in near-real time, despite Kaggle not officially supporting log streaming. This tool is a workaround reference implementation, designed for robustness, clarity, and repeatability.

## Overview

The `kaggle-log-streamer` periodically polls Kaggle notebook logs, appends only new log output to stdout, never repeats already printed lines, detects successful completion based on a specific log terminator, and exits cleanly when the notebook finishes.

This tool uses the Kaggle API through a managed Python virtual environment to fetch notebook logs at regular intervals, providing near real-time visibility into notebook execution.

## Installation

### Prerequisites

- Rust (with Cargo)
- Python 3
- A Kaggle account with API token

### Install

```bash
# Clone the repository
git clone https://github.com/nymessence/kaggle-log-streamer.git
cd kaggle-log-streamer

# Run the installer script
./install.sh
```

The installer will:
- Build the Rust binary
- Install it to `/usr/local/bin/kaggle-log-streamer`
- Create a Python virtual environment at `/usr/local/bin/.kaggle-log-streamer_venv`
- Install the Kaggle Python package in the virtual environment

## Usage

### Basic Usage

```bash
kaggle-log-streamer \
  --notebook yourname/program \
  --accelerator gpu \
  --update-interval 5 \
  --kaggle-token $KAGGLE_API_TOKEN
```

### Example Usage (Local Testing)

```bash
kaggle-log-streamer \
  --notebook erickmagyar/counter \
  --accelerator tpu \
  --update-interval 5 \
  --kaggle-token $KAGGLE_API_TOKEN
```

## Flags

### Required

- `--notebook <owner/notebook>`: Kaggle notebook identifier in format owner/notebook
- `--kaggle-token <token>`: Kaggle API token (can also be provided via KAGGLE_API_TOKEN environment variable)

### Optional

- `--update-interval <seconds>`: Update interval in seconds (default: 5)
- `--accelerator <type>`: Accelerator type (cpu, gpu, tpu) - affects startup delay and hang detection thresholds

## Accelerator Flag Semantics

The `--accelerator` flag controls how the streamer interprets runtime behavior and adjusts timing parameters:

- `cpu`: Minimal startup delay (30s), hang timeout (5min)
- `gpu`: T4 x2, longer cold start expected (120s startup, 10min timeout)
- `tpu`: v5e-8, longest initialization window (240s startup, 15min timeout)

The streamer does not provision accelerators itself. The value is used to validate expectations about startup delays, adjust stall/hang detection thresholds, and improve diagnostic messages.

## Security

- The Kaggle token is never committed to the repository
- No secrets are stored on disk
- Environment variables are preferred for token handling
- The token is only used for API authentication with Kaggle

## Log Streaming Behavior

- Polls Kaggle logs at the specified interval
- Maintains an internal cursor of previously seen output
- Prints only newly observed log lines to stdout
- Continues until completion is detected
- Exits successfully when the notebook finishes

## Completion Signal

The notebook is considered finished when the log output contains a line matching:
```
[NbConvertApp] Writing xxxxx bytes to __results__.html
```

Once detected:
- Prints remaining unseen logs
- Exits successfully
- Stops further polling

## Kaggle API Reality Acknowledgement

The Kaggle API does not officially support live log streaming. This tool is explicitly a workaround reference implementation using polling. The documentation states this clearly.

## Dataset-Based Log Workaround (Reference Pattern)

Inside a Kaggle notebook, logs may be written to a file and periodically uploaded as a dataset version:

```python
import os
import time

results_dir = './output_logs'
log_file_path = os.path.join(results_dir, 'run.log')
os.makedirs(results_dir, exist_ok=True)

def update_kaggle_dataset_log(comment):
    cmd = f'kaggle datasets version -p {results_dir} --dir-mode zip -m "{comment}"'
    os.system(cmd)

for i in range(10):
    log_message = f"Iteration {i}: status update at {time.ctime()}\n"
    print(log_message)
    with open(log_file_path, 'a') as f:
        f.write(log_message)

    if i % 2 == 0 and i > 0:
        update_kaggle_dataset_log(f"Updating log file at iteration {i}")

    time.sleep(10)

update_kaggle_dataset_log("Run finished")
```

This pattern is documented as one supported strategy for enabling streaming.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests if applicable
5. Submit a pull request

## License

This project is licensed under the terms specified in the LICENSE file.
