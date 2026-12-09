use soroban_sdk::{contracttype, Address, Symbol};

/// Status of a bounty.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum BountyStatus {
    Open,
    Assigned,
    Completed,
    Cancelled,
}

/// A bounty with its details.
#[contracttype]
#[derive(Clone)]
pub struct Bounty {
    pub id: u32,
    pub creator: Address,
    pub reward_amount: i128,
    pub description: Symbol,
    pub status: BountyStatus,
    pub assigned_to: Option<Address>,
    pub created_at: u64,
}

/// Update parameters for a bounty.
#[contracttype]
#[derive(Clone)]
pub struct BountyUpdate {
    pub description: Option<Symbol>,
    pub reward_amount: Option<i128>,
}
