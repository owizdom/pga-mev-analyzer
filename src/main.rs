//! PGA MEV Analyzer - Real-time Ethereum Mempool Monitor
//! 
//! A command-line tool for analyzing Priority Gas Auction (PGA) transactions
//! and detecting MEV opportunities in the Ethereum mempool using real node data.

use clap::{Parser, Subcommand};
use pga_mev_analyzer::{PGAAnalyzer, EthereumTransaction, TransactionStatus};
use std::time::Duration;
use colored::*;
use reqwest::Client;
use serde_json::{json, Value};
use tokio::time::sleep;

// Configuration constants
const INFURA_API_KEY: &str = "4a450086144f4df4b85c372a7c9e08b2";
const DEFAULT_HTTP_URL: &str = "https://mainnet.infura.io/v3/4a450086144f4df4b85c372a7c9e08b2";
const DEFAULT_WS_URL: &str = "wss://mainnet.infura.io/ws/v3/4a450086144f4df4b85c372a7c9e08b2";

#[derive(Parser)]
#[command(name = "pga-mev-analyzer")]
#[command(about = "Priority Gas Auction MEV Analyzer for Ethereum - Real-time Mempool Monitoring")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Monitor real-time mempool from Ethereum node
    Monitor {
        /// Ethereum node RPC URL (WebSocket or HTTP)
        #[arg(short, long, default_value = DEFAULT_WS_URL)]
        rpc_url: String,
        /// HTTP RPC URL for fallback
        #[arg(long, default_value = DEFAULT_HTTP_URL)]
        http_url: String,
    },
    /// Analyze specific transaction hash
    Analyze {
        /// Transaction hash to analyze
        hash: String,
        /// Ethereum node RPC URL
        #[arg(short, long, default_value = DEFAULT_HTTP_URL)]
        rpc_url: String,
    },
    /// Get current mempool status
    Status {
        /// Ethereum node RPC URL
        #[arg(short, long, default_value = DEFAULT_HTTP_URL)]
        rpc_url: String,
    },
}

/// Ethereum RPC client for interacting with nodes
struct EthereumClient {
    http_client: Client,
    rpc_url: String,
}

impl EthereumClient {
    fn new(rpc_url: String) -> Self {
        Self {
            http_client: Client::new(),
            rpc_url,
        }
    }

    /// Get pending transactions from mempool
    async fn get_pending_transactions(&self) -> Result<Vec<EthereumTransaction>, Box<dyn std::error::Error>> {
        // Try txpool_content first (if supported)
        let txpool_request = json!({
            "jsonrpc": "2.0",
            "method": "txpool_content",
            "params": [],
            "id": 1
        });

        let txpool_response = self.http_client
            .post(&self.rpc_url)
            .json(&txpool_request)
            .send()
            .await;

        if let Ok(response) = txpool_response {
            let response_json: Value = response.json().await?;
            if let Some(result) = response_json.get("result") {
                return self.parse_mempool_content(result);
            }
        }

        // Fallback to eth_getBlockByNumber with "pending"
        let block_request = json!({
            "jsonrpc": "2.0",
            "method": "eth_getBlockByNumber",
            "params": ["pending", true],
            "id": 1
        });

        let response = self.http_client
            .post(&self.rpc_url)
            .json(&block_request)
            .send()
            .await?;

        let response_json: Value = response.json().await?;
        
        if let Some(result) = response_json.get("result") {
            self.parse_block_transactions(result)
        } else {
            Err("Failed to get pending block".into())
        }
    }

    /// Parse mempool content from RPC response
    fn parse_mempool_content(&self, content: &Value) -> Result<Vec<EthereumTransaction>, Box<dyn std::error::Error>> {
        let mut transactions = Vec::new();
        
        if let Some(pending) = content.get("pending") {
            for (from_address, nonce_map) in pending.as_object().unwrap() {
                for (nonce_str, tx_data) in nonce_map.as_object().unwrap() {
                    if let Ok(nonce) = nonce_str.parse::<u64>() {
                        if let Some(tx) = self.parse_transaction_data(from_address, nonce, tx_data)? {
                            transactions.push(tx);
                        }
                    }
                }
            }
        }
        
        Ok(transactions)
    }

    /// Parse transactions from block data
    fn parse_block_transactions(&self, block: &Value) -> Result<Vec<EthereumTransaction>, Box<dyn std::error::Error>> {
        let mut transactions = Vec::new();
        
        if let Some(txs) = block.get("transactions") {
            if let Some(tx_array) = txs.as_array() {
                for tx_data in tx_array {
                    if let Some(tx) = self.parse_transaction_from_block(tx_data)? {
                        transactions.push(tx);
                    }
                }
            }
        }
        
        Ok(transactions)
    }

    /// Parse individual transaction from block data
    fn parse_transaction_from_block(&self, tx_data: &Value) -> Result<Option<EthereumTransaction>, Box<dyn std::error::Error>> {
        let hash = tx_data.get("hash")
            .and_then(|h| h.as_str())
            .ok_or("Missing transaction hash")?;
        
        let from = tx_data.get("from")
            .and_then(|f| f.as_str())
            .ok_or("Missing from address")?;
        
        let nonce = tx_data.get("nonce")
            .and_then(|n| n.as_str())
            .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0);
        
        let to = tx_data.get("to")
            .and_then(|t| t.as_str())
            .map(|s| s.to_string());
        
        let gas_price = tx_data.get("gasPrice")
            .and_then(|g| g.as_str())
            .and_then(|s| u128::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0);
        
        let gas_limit = tx_data.get("gas")
            .and_then(|g| g.as_str())
            .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(21000);
        
        let value = tx_data.get("value")
            .and_then(|v| v.as_str())
            .and_then(|s| u128::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0);
        
        let data = tx_data.get("input")
            .and_then(|i| i.as_str())
            .unwrap_or("0x")
            .to_string();

        Ok(Some(EthereumTransaction {
            hash: hash.to_string(),
            from: from.to_string(),
            to,
            nonce,
            gas_price,
            gas_limit,
            value,
            data,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            block_number: None,
            status: TransactionStatus::Pending,
        }))
    }

    /// Parse individual transaction data
    fn parse_transaction_data(&self, from: &str, nonce: u64, tx_data: &Value) -> Result<Option<EthereumTransaction>, Box<dyn std::error::Error>> {
        let hash = tx_data.get("hash")
            .and_then(|h| h.as_str())
            .ok_or("Missing transaction hash")?;
        
        let to = tx_data.get("to")
            .and_then(|t| t.as_str())
            .map(|s| s.to_string());
        
        let gas_price = tx_data.get("gasPrice")
            .and_then(|g| g.as_str())
            .and_then(|s| u128::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0);
        
        let gas_limit = tx_data.get("gas")
            .and_then(|g| g.as_str())
            .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(21000);
        
        let value = tx_data.get("value")
            .and_then(|v| v.as_str())
            .and_then(|s| u128::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0);
        
        let data = tx_data.get("input")
            .and_then(|i| i.as_str())
            .unwrap_or("0x")
            .to_string();

        Ok(Some(EthereumTransaction {
            hash: hash.to_string(),
            from: from.to_string(),
            to,
            nonce,
            gas_price,
            gas_limit,
            value,
            data,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            block_number: None,
            status: TransactionStatus::Pending,
        }))
    }

    /// Get specific transaction by hash
    async fn get_transaction(&self, hash: &str) -> Result<Option<EthereumTransaction>, Box<dyn std::error::Error>> {
        let request_body = json!({
            "jsonrpc": "2.0",
            "method": "eth_getTransactionByHash",
            "params": [hash],
            "id": 1
        });

        let response = self.http_client
            .post(&self.rpc_url)
            .json(&request_body)
            .send()
            .await?;

        let response_json: Value = response.json().await?;
        
        if let Some(result) = response_json.get("result") {
            if result.is_null() {
                return Ok(None);
            }
            
            let from = result.get("from")
                .and_then(|f| f.as_str())
                .ok_or("Missing from address")?;
            
            let nonce = result.get("nonce")
                .and_then(|n| n.as_str())
                .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                .unwrap_or(0);
            
            let to = result.get("to")
                .and_then(|t| t.as_str())
                .map(|s| s.to_string());
            
            let gas_price = result.get("gasPrice")
                .and_then(|g| g.as_str())
                .and_then(|s| u128::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                .unwrap_or(0);
            
            let gas_limit = result.get("gas")
                .and_then(|g| g.as_str())
                .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                .unwrap_or(21000);
            
            let value = result.get("value")
                .and_then(|v| v.as_str())
                .and_then(|s| u128::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                .unwrap_or(0);
            
            let data = result.get("input")
                .and_then(|i| i.as_str())
                .unwrap_or("0x")
                .to_string();
            
            let block_number = result.get("blockNumber")
                .and_then(|b| b.as_str())
                .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok());
            
            let status = if block_number.is_some() {
                TransactionStatus::Included
            } else {
                TransactionStatus::Pending
            };

            Ok(Some(EthereumTransaction {
                hash: hash.to_string(),
                from: from.to_string(),
                to,
                nonce,
                gas_price,
                gas_limit,
                value,
                data,
                timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
                block_number,
                status,
            }))
        } else {
            Ok(None)
        }
    }
}

/// Run real-time monitoring
async fn run_monitoring(rpc_url: String, http_url: String) -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", "🔍 PGA MEV Analyzer - Real-time Mempool Monitoring".bright_blue().bold());
    println!("{}", "=".repeat(60).bright_blue());
    println!();
    
    println!("🌐 Connecting to Ethereum node...");
    println!("WebSocket URL: {}", rpc_url.bright_white());
    println!("HTTP URL: {}", http_url.bright_white());
    println!();
    
    let client = EthereumClient::new(http_url);
    let mut analyzer = PGAAnalyzer::new();
    
    println!("{}", "🔄 Starting real-time monitoring...".yellow().bold());
    println!("{}", "Press Ctrl+C to stop".dimmed());
    println!();
    
    let mut iteration = 0;
    loop {
        iteration += 1;
        
        // Fetch pending transactions from mempool
        match client.get_pending_transactions().await {
            Ok(transactions) => {
                println!("📥 Fetched {} pending transactions", transactions.len().to_string().bright_green());
                
                // Add transactions to analyzer
                for tx in transactions {
                    analyzer.add_transaction(tx);
                }
                
                // Analyze PGA transactions
                let pga_groups = analyzer.identify_pga_transactions();
                if !pga_groups.is_empty() {
                    println!("🎯 Found {} PGA groups:", pga_groups.len().to_string().bright_yellow());
                    
                    for (i, group) in pga_groups.iter().enumerate() {
                        println!("  {}. {} | Nonce: {} | Txs: {} | Gas: {} - {} Gwei",
                                 i + 1,
                                 &group.sender[0..8],
                                 group.nonce,
                                 group.transactions.len(),
                                 group.lowest_gas_price / 1_000_000_000,
                                 group.highest_gas_price / 1_000_000_000
                        );
                    }
                }
                
                // Analyze MEV opportunities
                let mev_opportunities = analyzer.analyze_mev_opportunities();
                if !mev_opportunities.is_empty() {
                    println!("💰 Found {} MEV opportunities:", mev_opportunities.len().to_string().bright_magenta());
                    
                    for (i, opportunity) in mev_opportunities.iter().enumerate() {
                        println!("  {}. {} | MEV: {:.4} ETH | Competition: {:?}",
                                 i + 1,
                                 &opportunity.pga_group.sender[0..8],
                                 opportunity.estimated_mev_value as f64 / 1e18,
                                 opportunity.competition_level
                        );
                    }
                }
                
                // Display statistics
                let stats = analyzer.get_pga_statistics();
                println!("📊 Stats: {} PGA groups, {} total txs, {} Gwei avg gas",
                         stats.active_pga_groups,
                         stats.total_transactions,
                         stats.avg_gas_price / 1_000_000_000
                );
                
                // Clean up old data
                analyzer.cleanup_old_data(300); // 5 minutes
                
            }
            Err(e) => {
                println!("❌ Error fetching transactions: {}", e.to_string().red());
            }
        }
        
        println!("{}", "-".repeat(60).dimmed());
        
        // Wait before next iteration
        sleep(Duration::from_secs(5)).await;
    }
}

/// Analyze specific transaction
async fn run_analysis(hash: String, rpc_url: String) -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", "🔍 PGA MEV Analyzer - Transaction Analysis".bright_blue().bold());
    println!("{}", "=".repeat(50).bright_blue());
    println!();
    
    println!("Transaction Hash: {}", hash.bright_white());
    println!("RPC URL: {}", rpc_url.bright_white());
    println!();
    
    let client = EthereumClient::new(rpc_url);
    
    println!("🔍 Fetching transaction data...");
    match client.get_transaction(&hash).await? {
        Some(tx) => {
            println!("✅ Transaction found!");
            println!("From: {}", tx.from.bright_white());
            println!("To: {}", tx.to.as_deref().unwrap_or("Contract Creation").bright_white());
            println!("Nonce: {}", tx.nonce.to_string().bright_white());
            println!("Gas Price: {} Gwei", tx.gas_price / 1_000_000_000);
            println!("Value: {} ETH", tx.value as f64 / 1e18);
            println!("Status: {:?}", tx.status);
            
            // Analyze for PGA patterns
            let mut analyzer = PGAAnalyzer::new();
            analyzer.add_transaction(tx);
            
            let pga_groups = analyzer.identify_pga_transactions();
            if !pga_groups.is_empty() {
                println!("\n🎯 This transaction is part of a PGA group!");
                for group in pga_groups {
                    println!("  Sender: {}", group.sender);
                    println!("  Nonce: {}", group.nonce);
                    println!("  Competing transactions: {}", group.transactions.len());
                    println!("  Gas price range: {} - {} Gwei",
                             group.lowest_gas_price / 1_000_000_000,
                             group.highest_gas_price / 1_000_000_000);
                }
            } else {
                println!("\nℹ️  No PGA patterns detected for this transaction.");
            }
        }
        None => {
            println!("❌ Transaction not found or not in mempool.");
        }
    }
    
    Ok(())
}

/// Get current mempool status
async fn run_status(rpc_url: String) -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", "🔍 PGA MEV Analyzer - Mempool Status".bright_blue().bold());
    println!("{}", "=".repeat(50).bright_blue());
    println!();
    
    let client = EthereumClient::new(rpc_url);
    
    println!("📊 Fetching mempool status...");
    match client.get_pending_transactions().await {
        Ok(transactions) => {
            println!("✅ Mempool accessible!");
            println!("Total pending transactions: {}", transactions.len().to_string().bright_green());
            
            let mut analyzer = PGAAnalyzer::new();
            for tx in transactions {
                analyzer.add_transaction(tx);
            }
            
            let stats = analyzer.get_pga_statistics();
            println!("\n📈 Mempool Analysis:");
            println!("  PGA Groups: {}", stats.active_pga_groups);
            println!("  Total Transactions: {}", stats.total_transactions);
            println!("  Average Gas Price: {} Gwei", stats.avg_gas_price / 1_000_000_000);
            println!("  MEV Opportunities: {}", stats.mev_opportunities_count);
        }
        Err(e) => {
            println!("❌ Error accessing mempool: {}", e.to_string().red());
            println!("Please check your RPC URL and API key.");
        }
    }
    
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    
    match cli.command {
        Commands::Monitor { rpc_url, http_url } => {
            run_monitoring(rpc_url, http_url).await?;
        }
        Commands::Analyze { hash, rpc_url } => {
            run_analysis(hash, rpc_url).await?;
        }
        Commands::Status { rpc_url } => {
            run_status(rpc_url).await?;
        }
    }
    
    Ok(())
}