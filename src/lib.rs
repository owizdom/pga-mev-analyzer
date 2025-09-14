//! PGA (Priority Gas Auction) MEV Analyzer
//! 
//! A comprehensive library for identifying and analyzing Priority Gas Auction (PGA) transactions
//! in the Ethereum mempool to detect MEV (Maximal Extractable Value) opportunities.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};

/// Represents an Ethereum transaction with MEV-relevant fields
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EthereumTransaction {
    pub hash: String,
    pub from: String,           // Sender address
    pub to: Option<String>,     // Recipient address
    pub nonce: u64,            // Transaction nonce
    pub gas_price: u128,       // Gas price in wei
    pub gas_limit: u64,        // Gas limit
    pub value: u128,           // Value in wei
    pub data: String,          // Transaction data (hex)
    pub timestamp: u64,        // Unix timestamp
    pub block_number: Option<u64>, // Block number if included
    pub status: TransactionStatus,
}

/// Transaction status in the mempool/blockchain
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransactionStatus {
    Pending,    // In mempool
    Included,   // Included in a block
    Dropped,    // Dropped from mempool
}

/// Represents a group of PGA transactions (same sender + nonce)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PGAGroup {
    pub sender: String,
    pub nonce: u64,
    pub transactions: Vec<EthereumTransaction>,
    pub highest_gas_price: u128,
    pub lowest_gas_price: u128,
    pub gas_price_spread: u128,
    pub mev_opportunity_score: f64,
    pub created_at: u64,
    pub last_updated: u64,
}

/// MEV opportunity analysis result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MEVOpportunity {
    pub pga_group: PGAGroup,
    pub estimated_mev_value: u128,
    pub competition_level: CompetitionLevel,
    pub time_to_inclusion_estimate: u64, // seconds
    pub arbitrage_potential: f64,
}

/// Competition level for PGA transactions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CompetitionLevel {
    Low,        // 1-2 competing transactions
    Medium,     // 3-5 competing transactions
    High,       // 6-10 competing transactions
    Extreme,    // 10+ competing transactions
}

/// PGA Analyzer for identifying and analyzing MEV opportunities
pub struct PGAAnalyzer {
    mempool_transactions: HashMap<String, EthereumTransaction>,
    pga_groups: HashMap<String, PGAGroup>,
    mev_opportunities: Vec<MEVOpportunity>,
}

impl PGAAnalyzer {
    /// Create a new PGA analyzer
    pub fn new() -> Self {
        Self {
            mempool_transactions: HashMap::new(),
            pga_groups: HashMap::new(),
            mev_opportunities: Vec::new(),
        }
    }

    /// Add a transaction to the analyzer
    pub fn add_transaction(&mut self, tx: EthereumTransaction) {
        // Store transaction in mempool
        self.mempool_transactions.insert(tx.hash.clone(), tx.clone());
        
        // Update or create PGA group
        self.update_pga_group(tx);
    }

    /// Update PGA group with new transaction
    fn update_pga_group(&mut self, tx: EthereumTransaction) {
        let group_key = format!("{}:{}", tx.from, tx.nonce);
        
        if let Some(group) = self.pga_groups.get_mut(&group_key) {
            // Add transaction to existing group
            group.transactions.push(tx.clone());
            group.last_updated = current_timestamp();
            
            // Update gas price statistics inline to avoid borrowing issues
            if !group.transactions.is_empty() {
                group.transactions.sort_by(|a, b| b.gas_price.cmp(&a.gas_price));
                group.highest_gas_price = group.transactions[0].gas_price;
                group.lowest_gas_price = group.transactions.last().unwrap().gas_price;
                group.gas_price_spread = group.highest_gas_price - group.lowest_gas_price;
                group.mev_opportunity_score = Self::calculate_mev_score(group);
            }
        } else {
            // Create new PGA group
            let mut group = PGAGroup {
                sender: tx.from.clone(),
                nonce: tx.nonce,
                transactions: vec![tx.clone()],
                highest_gas_price: tx.gas_price,
                lowest_gas_price: tx.gas_price,
                gas_price_spread: 0,
                mev_opportunity_score: 0.0,
                created_at: current_timestamp(),
                last_updated: current_timestamp(),
            };
            
            // Update statistics for new group
            if !group.transactions.is_empty() {
                group.transactions.sort_by(|a, b| b.gas_price.cmp(&a.gas_price));
                group.highest_gas_price = group.transactions[0].gas_price;
                group.lowest_gas_price = group.transactions.last().unwrap().gas_price;
                group.gas_price_spread = group.highest_gas_price - group.lowest_gas_price;
                group.mev_opportunity_score = Self::calculate_mev_score(&group);
            }
            
            self.pga_groups.insert(group_key, group);
        }
    }


    /// Calculate MEV opportunity score for a PGA group
    fn calculate_mev_score(group: &PGAGroup) -> f64 {
        let transaction_count = group.transactions.len() as f64;
        let gas_price_ratio = if group.lowest_gas_price > 0 {
            group.highest_gas_price as f64 / group.lowest_gas_price as f64
        } else {
            1.0
        };
        
        // Base score from competition intensity
        let competition_score = transaction_count * 0.3;
        
        // Gas price escalation score
        let escalation_score = (gas_price_ratio - 1.0) * 0.4;
        
        // Time-based decay (older groups get lower scores)
        let age_penalty = Self::calculate_age_penalty(group.created_at);
        
        (competition_score + escalation_score) * (1.0 - age_penalty)
    }

    /// Calculate age penalty for older PGA groups
    fn calculate_age_penalty(created_at: u64) -> f64 {
        let current_time = current_timestamp();
        let age_seconds = current_time - created_at;
        
        // Linear decay over 5 minutes
        let max_age = 300.0; // 5 minutes
        (age_seconds as f64 / max_age).min(0.5) // Max 50% penalty
    }

    /// Identify PGA transactions (transactions with same sender and nonce)
    pub fn identify_pga_transactions(&self) -> Vec<&PGAGroup> {
        self.pga_groups
            .values()
            .filter(|group| group.transactions.len() > 1)
            .collect()
    }

    /// Analyze MEV opportunities from PGA groups
    pub fn analyze_mev_opportunities(&mut self) -> Vec<MEVOpportunity> {
        self.mev_opportunities.clear();
        
        for group in self.pga_groups.values() {
            if group.transactions.len() > 1 {
                let opportunity = self.create_mev_opportunity(group);
                self.mev_opportunities.push(opportunity);
            }
        }
        
        // Sort by MEV value (descending)
        self.mev_opportunities.sort_by(|a, b| b.estimated_mev_value.cmp(&a.estimated_mev_value));
        self.mev_opportunities.clone()
    }

    /// Create MEV opportunity from PGA group
    fn create_mev_opportunity(&self, group: &PGAGroup) -> MEVOpportunity {
        let competition_level = self.determine_competition_level(group.transactions.len());
        let estimated_mev_value = self.estimate_mev_value(group);
        let arbitrage_potential = self.calculate_arbitrage_potential(group);
        
        MEVOpportunity {
            pga_group: group.clone(),
            estimated_mev_value,
            competition_level,
            time_to_inclusion_estimate: self.estimate_inclusion_time(group),
            arbitrage_potential,
        }
    }

    /// Determine competition level based on transaction count
    fn determine_competition_level(&self, tx_count: usize) -> CompetitionLevel {
        match tx_count {
            1..=2 => CompetitionLevel::Low,
            3..=5 => CompetitionLevel::Medium,
            6..=10 => CompetitionLevel::High,
            _ => CompetitionLevel::Extreme,
        }
    }

    /// Estimate MEV value from gas price competition
    fn estimate_mev_value(&self, group: &PGAGroup) -> u128 {
        // Simple estimation based on gas price spread and transaction value
        let avg_value: u128 = group.transactions.iter()
            .map(|tx| tx.value)
            .sum::<u128>() / group.transactions.len() as u128;
        
        // MEV value is proportional to gas price spread and transaction value
        let gas_price_factor = group.gas_price_spread as f64 / 1_000_000_000.0; // Convert to Gwei
        let value_factor = avg_value as f64 / 1_000_000_000_000_000_000.0; // Convert to ETH
        
        ((gas_price_factor * value_factor * 0.1) * 1_000_000_000_000_000_000.0) as u128
    }

    /// Calculate arbitrage potential
    fn calculate_arbitrage_potential(&self, group: &PGAGroup) -> f64 {
        let gas_price_ratio = if group.lowest_gas_price > 0 {
            group.highest_gas_price as f64 / group.lowest_gas_price as f64
        } else {
            1.0
        };
        
        // Higher ratio indicates more arbitrage potential
        (gas_price_ratio - 1.0) * 100.0
    }

    /// Estimate time to inclusion based on gas price
    fn estimate_inclusion_time(&self, group: &PGAGroup) -> u64 {
        // Simple estimation: higher gas price = faster inclusion
        let base_time = 30; // 30 seconds base
        let gas_price_gwei = group.highest_gas_price / 1_000_000_000;
        
        if gas_price_gwei > 50 {
            base_time / 2 // High gas price = faster
        } else if gas_price_gwei > 20 {
            base_time
        } else {
            base_time * 2 // Low gas price = slower
        }
    }

    /// Get statistics about PGA activity
    pub fn get_pga_statistics(&self) -> PGAStatistics {
        let total_pga_groups = self.pga_groups.len();
        let active_pga_groups = self.pga_groups.values()
            .filter(|group| group.transactions.len() > 1)
            .count();
        
        let total_transactions = self.mempool_transactions.len();
        let pga_transactions = self.pga_groups.values()
            .map(|group| group.transactions.len())
            .sum::<usize>();
        
        let avg_gas_price = if !self.mempool_transactions.is_empty() {
            self.mempool_transactions.values()
                .map(|tx| tx.gas_price)
                .sum::<u128>() / self.mempool_transactions.len() as u128
        } else {
            0
        };

        PGAStatistics {
            total_pga_groups,
            active_pga_groups,
            total_transactions,
            pga_transactions,
            avg_gas_price,
            mev_opportunities_count: self.mev_opportunities.len(),
        }
    }

    /// Clean up old transactions and groups
    pub fn cleanup_old_data(&mut self, max_age_seconds: u64) {
        let current_time = current_timestamp();
        
        // Remove old transactions
        self.mempool_transactions.retain(|_, tx| {
            current_time - tx.timestamp < max_age_seconds
        });
        
        // Remove old PGA groups
        self.pga_groups.retain(|_, group| {
            current_time - group.last_updated < max_age_seconds
        });
    }
}

/// Statistics about PGA activity
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PGAStatistics {
    pub total_pga_groups: usize,
    pub active_pga_groups: usize,
    pub total_transactions: usize,
    pub pga_transactions: usize,
    pub avg_gas_price: u128,
    pub mev_opportunities_count: usize,
}

/// Utility function to get current timestamp
fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_transaction(hash: &str, from: &str, nonce: u64, gas_price: u128) -> EthereumTransaction {
        EthereumTransaction {
            hash: hash.to_string(),
            from: from.to_string(),
            to: Some("0x742d35Cc6634C0532925a3b8D4C9db96C4b4d8b6".to_string()),
            nonce,
            gas_price,
            gas_limit: 21000,
            value: 1000000000000000000, // 1 ETH
            data: "0x".to_string(),
            timestamp: current_timestamp(),
            block_number: None,
            status: TransactionStatus::Pending,
        }
    }

    #[test]
    fn test_pga_group_creation() {
        let mut analyzer = PGAAnalyzer::new();
        
        // Add first transaction
        let tx1 = create_test_transaction("0x1", "0x123", 1, 20_000_000_000);
        analyzer.add_transaction(tx1);
        
        // Add second transaction with same sender and nonce (PGA)
        let tx2 = create_test_transaction("0x2", "0x123", 1, 25_000_000_000);
        analyzer.add_transaction(tx2);
        
        let pga_groups = analyzer.identify_pga_transactions();
        assert_eq!(pga_groups.len(), 1);
        assert_eq!(pga_groups[0].transactions.len(), 2);
    }

    #[test]
    fn test_mev_opportunity_analysis() {
        let mut analyzer = PGAAnalyzer::new();
        
        // Create a competitive PGA scenario
        let tx1 = create_test_transaction("0x1", "0x123", 1, 20_000_000_000);
        let tx2 = create_test_transaction("0x2", "0x123", 1, 30_000_000_000);
        let tx3 = create_test_transaction("0x3", "0x123", 1, 40_000_000_000);
        
        analyzer.add_transaction(tx1);
        analyzer.add_transaction(tx2);
        analyzer.add_transaction(tx3);
        
        let opportunities = analyzer.analyze_mev_opportunities();
        assert_eq!(opportunities.len(), 1);
        assert!(opportunities[0].estimated_mev_value > 0);
    }
}
