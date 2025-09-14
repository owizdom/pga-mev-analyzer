# PGA MEV Analyzer 🔍

A high-performance Rust tool for real-time analysis of Priority Gas Auction (PGA) transactions in the Ethereum mempool to detect MEV (Maximal Extractable Value) opportunities.

## What are PGA Transactions?

Priority Gas Auctions occur when multiple transactions from the same sender with identical nonces compete for inclusion in the next block by offering increasingly higher gas prices. This creates MEV opportunities for arbitrageurs and MEV bots.

## Installation

### Prerequisites
- Rust 1.70+ 
- Access to an Ethereum node (Infura, Alchemy, or local node)

### Build from Source
```bash
# Clone the repository
git clone https://github.com/yourusername/pga-mev-analyzer.git
cd pga-mev-analyzer

# Build the project
cargo build --release

# The binary will be available at target/release/pga-mev-analyzer
```

## Quick Start

### 1. Get an Ethereum RPC URL
You'll need access to an Ethereum node. Here are some options:

**Infura (Recommended)**
1. Sign up at [infura.io](https://infura.io)
2. Create a new project
3. Copy your project ID
4. Use: `https://mainnet.infura.io/v3/YOUR_PROJECT_ID`

**Alchemy**
1. Sign up at [alchemy.com](https://alchemy.com)
2. Create a new app
3. Copy your API key
4. Use: `https://eth-mainnet.g.alchemy.com/v2/YOUR_API_KEY`

**Local Node**
- If running a local Ethereum node: `http://localhost:8545`

### 2. Run Real-time Monitoring
```bash
# Monitor with Infura
./target/release/pga-mev-analyzer monitor \
  --rpc-url "wss://mainnet.infura.io/ws/v3/YOUR_PROJECT_ID" \
  --http-url "https://mainnet.infura.io/v3/YOUR_PROJECT_ID"

# Monitor with Alchemy
./target/release/pga-mev-analyzer monitor \
  --rpc-url "wss://eth-mainnet.g.alchemy.com/v2/YOUR_API_KEY" \
  --http-url "https://eth-mainnet.g.alchemy.com/v2/YOUR_API_KEY"
```

### 3. Analyze Specific Transaction
```bash
# Analyze a specific transaction
./target/release/pga-mev-analyzer analyze 0x1234567890abcdef... \
  --rpc-url "https://mainnet.infura.io/v3/YOUR_PROJECT_ID"
```

### 4. Check Mempool Status
```bash
# Get current mempool status
./target/release/pga-mev-analyzer status \
  --rpc-url "https://mainnet.infura.io/v3/YOUR_PROJECT_ID"
```

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add some amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Disclaimer

This tool is for educational and research purposes. MEV extraction involves financial risk and should be used responsibly. Always verify transactions and understand the risks before engaging in MEV activities.


## Support

- 📧 Email: support@pga-mev-analyzer.com
- 🐛 Issues: [GitHub Issues](https://github.com/yourusername/pga-mev-analyzer/issues)
- 💬 Discussions: [GitHub Discussions](https://github.com/yourusername/pga-mev-analyzer/discussions)