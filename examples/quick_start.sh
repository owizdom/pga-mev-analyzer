#!/bin/bash

# PGA MEV Analyzer - Quick Start Script
# This script demonstrates how to use the PGA MEV Analyzer with real Ethereum data

echo "🔍 PGA MEV Analyzer - Quick Start"
echo "================================="
echo ""

# Check if the binary exists
if [ ! -f "./target/release/pga-mev-analyzer" ]; then
    echo "❌ Binary not found. Please build the project first:"
    echo "   cargo build --release"
    exit 1
fi

# Check if RPC URL is provided
if [ -z "$1" ]; then
    echo "Usage: $0 <RPC_URL>"
    echo ""
    echo "Examples:"
    echo "  $0 https://mainnet.infura.io/v3/YOUR_PROJECT_ID"
    echo "  $0 https://eth-mainnet.g.alchemy.com/v2/YOUR_API_KEY"
    echo "  $0 http://localhost:8545"
    echo ""
    echo "Get a free RPC URL from:"
    echo "  - Infura: https://infura.io"
    echo "  - Alchemy: https://alchemy.com"
    exit 1
fi

RPC_URL="$1"

echo "🌐 Using RPC URL: $RPC_URL"
echo ""

# Function to run with error handling
run_command() {
    local cmd="$1"
    local description="$2"
    
    echo "🔄 $description..."
    if eval "$cmd"; then
        echo "✅ $description completed successfully"
    else
        echo "❌ $description failed"
        return 1
    fi
    echo ""
}

# 1. Check mempool status
echo "1️⃣ Checking mempool status..."
run_command "./target/release/pga-mev-analyzer status --rpc-url \"$RPC_URL\"" "Mempool status check"

# 2. Start real-time monitoring (for 30 seconds)
echo "2️⃣ Starting real-time monitoring (30 seconds)..."
echo "   This will show live PGA transactions and MEV opportunities"
echo "   Press Ctrl+C to stop early"
echo ""

timeout 30s ./target/release/pga-mev-analyzer monitor \
    --rpc-url "$RPC_URL" \
    --http-url "$RPC_URL" || true

echo ""
echo "🎉 Quick start completed!"
echo ""
echo "Next steps:"
echo "  - Run 'pga-mev-analyzer monitor' for continuous monitoring"
echo "  - Use 'pga-mev-analyzer analyze <tx_hash>' to analyze specific transactions"
echo "  - Check the README.md for more advanced usage"
