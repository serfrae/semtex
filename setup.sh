#!/bin/sh

# Make Config Directory
mkdir -p ~/.config/semtex/

# Copy Config Template
cp Config.toml ~/.config/semtex/Config.toml

# Build and Install
cargo build --release && cargo install --path .
