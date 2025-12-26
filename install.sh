#!/bin/bash

# kaggle-log-streamer installer script
# Installs the kaggle-log-streamer binary to /usr/local/bin/
# Creates an internal Python virtual environment at /usr/local/bin/.kaggle-log-streamer_venv

set -e  # Exit immediately if a command exits with a non-zero status

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

echo -e "${GREEN}Installing kaggle-log-streamer...${NC}"

# Check if Rust is installed
if ! command -v cargo &> /dev/null; then
    echo -e "${RED}Error: Rust is not installed. Please install Rust first.${NC}" >&2
    echo "Visit https://www.rust-lang.org/tools/install to install Rust."
    exit 1
fi

# Check if Python3 is installed
if ! command -v python3 &> /dev/null; then
    echo -e "${RED}Error: Python3 is not installed.${NC}" >&2
    exit 1
fi

# Build the Rust binary
echo -e "${YELLOW}Building Rust binary...${NC}"
cargo build --release

# Define installation paths
BINARY_PATH="/usr/local/bin/kaggle-log-streamer"
VENV_PATH="/usr/local/bin/.kaggle-log-streamer_venv"

# Create the destination directory if it doesn't exist
sudo mkdir -p "$(dirname "$BINARY_PATH")"

# Install the binary
echo -e "${YELLOW}Installing binary to $BINARY_PATH...${NC}"
sudo cp target/release/kaggle-log-streamer "$BINARY_PATH"

# Make sure the binary is executable
sudo chmod +x "$BINARY_PATH"

# Create Python virtual environment
echo -e "${YELLOW}Setting up Python virtual environment at $VENV_PATH...${NC}"
if [ ! -d "$VENV_PATH" ]; then
    sudo python3 -m venv "$VENV_PATH"
    
    # Install/upgrade pip in the virtual environment
    echo -e "${YELLOW}Upgrading pip in virtual environment...${NC}"
    if [[ "$OSTYPE" == "msys" || "$OSTYPE" == "win32" ]]; then
        # Windows
        sudo "$VENV_PATH/Scripts/pip" install --upgrade pip
    else
        # Unix-like (macOS, Linux)
        sudo "$VENV_PATH/bin/pip" install --upgrade pip
    fi
    
    # Install kaggle package in the virtual environment
    echo -e "${YELLOW}Installing kaggle package in virtual environment...${NC}"
    if [[ "$OSTYPE" == "msys" || "$OSTYPE" == "win32" ]]; then
        # Windows
        sudo "$VENV_PATH/Scripts/pip" install kaggle
    else
        # Unix-like (macOS, Linux)
        sudo "$VENV_PATH/bin/pip" install kaggle
    fi
else
    echo -e "${GREEN}Virtual environment already exists at $VENV_PATH${NC}"
fi

echo -e "${GREEN}Installation completed successfully!${NC}"
echo -e "${GREEN}The kaggle-log-streamer binary is installed at $BINARY_PATH${NC}"
echo -e "${GREEN}The Python virtual environment is at $VENV_PATH${NC}"
echo ""
echo -e "${YELLOW}To use the tool, run:${NC}"
echo "kaggle-log-streamer --notebook yourname/program --kaggle-token \$KAGGLE_API_TOKEN"