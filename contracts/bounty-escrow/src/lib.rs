#![no_std]

use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env, Symbol, Map};
use crate::events;
use crate::storage;
use crate::types::{Bounty, BountyStatus, BountyUpdate};

#[contracttype]
pub enum DataKey {
    Bounties, // Map<BountyId, Bounty>
    BountyCount, // u32
}

/// Errors for bounty escrow operations.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum BountyEscrowError {
    BountyNotFound,
    InvalidStatus,
    Unauthorized,
    InvalidAmount,
    AlreadyAssigned,
    NotOpen,
}

const BOUNTY_ESCROW_INSTANCE_TTL_THRESHOLD: u32 = 17280;
const BOUNTY_ESCROW_INSTANCE_TTL_EXTEND: u32 = 518400;

#[contract]
pub struct BountyEscrow;

#[contractimpl]
impl BountyEscrow {
    /// Creates a new bounty with the specified reward amount.
    pub fn create_bounty(env: Env, creator: Address, reward_amount: i128, description: Symbol) -> u32 {
        creator.require_auth();
        assert!(reward_amount > 0, "reward amount must be positive");
        
        let mut bounties: Map<u32, Bounty> = env.storage().instance().get(&DataKey::Bounties).unwrap_or(Map::new(&env));
        let mut bounty_count: u32 = env.storage().instance().get(&DataKey::BountyCount).unwrap_or(0);
        
        bounty_count += 1;
        
        let bounty = Bounty {
            id: bounty_count,
            creator: creator.clone(),
            reward_amount,
            description,
            status: BountyStatus::Open,
            assigned_to: None,
            created_at: env.ledger().timestamp(),
        };
        
        bounties.set(bounty_count, bounty);
        env.storage().instance().set(&DataKey::Bounties, &bounties);
        env.storage().instance().set(&DataKey::BountyCount, &bounty_count);
        
        events::emit_bounty_created(&env, &creator, &reward_amount, &description, bounty_count);
        
        bounty_count
    }

    /// Updates an existing bounty if it's still open.
    pub fn update_bounty(env: Env, caller: Address, bounty_id: u32, update: BountyUpdate) -> bool {
        caller.require_auth();
        
        let mut bounties: Map<u32, Bounty> = env.storage().instance().get(&DataKey::Bounties).unwrap_or(Map::new(&env));
        
        let mut bounty = bounties.get(bounty_id).unwrap_or_else(|| {
            panic!("{}", BountyEscrowError::BountyNotFound.to_string());
        });
        
        // Only the creator can update the bounty
        assert!(bounty.creator == caller, "{}", BountyEscrowError::Unauthorized.to_string());
        
        // Only open bounties can be updated
        assert!(bounty.status == BountyStatus::Open, "{}", BountyEscrowError::NotOpen.to_string());
        
        // Update description if provided
        if let Some(new_description) = update.description {
            bounty.description = new_description;
        }
        
        // Update reward amount if provided (must be greater than current)
        if let Some(new_reward) = update.reward_amount {
            assert!(new_reward > bounty.reward_amount, "reward amount cannot be decreased");
            bounty.reward_amount = new_reward;
        }
        
        bounties.set(bounty_id, bounty);
        env.storage().instance().set(&DataKey::Bounties, &bounties);
        
        events::emit_bounty_updated(&env, &caller, bounty_id);
        
        true
    }

    /// Assigns a bounty to a worker.
    pub fn assign_bounty(env: Env, caller: Address, bounty_id: u32, worker: Address) {
        caller.require_auth();
        
        let mut bounties: Map<u32, Bounty> = env.storage().instance().get(&DataKey::Bounties).unwrap_or(Map::new(&env));
        
        let mut bounty = bounties.get(bounty_id).unwrap_or_else(|| {
            panic!("{}", BountyEscrowError::BountyNotFound.to_string());
        });
        
        // Only the creator can assign the bounty
        assert!(bounty.creator == caller, "{}", BountyEscrowError::Unauthorized.to_string());
        
        // Only open bounties can be assigned
        assert!(bounty.status == BountyStatus::Open, "{}", BountyEscrowError::InvalidStatus.to_string());
        
        // Mark as assigned
        bounty.status = BountyStatus::Assigned;
        bounty.assigned_to = Some(worker.clone());
        
        bounties.set(bounty_id, bounty);
        env.storage().instance().set(&DataKey::Bounties, &bounties);
        
        events::emit_bounty_assigned(&env, &caller, bounty_id, &worker);
    }

    /// Completes a bounty and transfers the reward to the worker.
    pub fn complete_bounty(env: Env, caller: Address, bounty_id: u32) {
        caller.require_auth();
        
        let mut bounties: Map<u32, Bounty> = env.storage().instance().get(&DataKey::Bounties).unwrap_or(Map::new(&env));
        
        let mut bounty = bounties.get(bounty_id).unwrap_or_else(|| {
            panic!("{}", BountyEscrowError::BountyNotFound.to_string());
        });
        
        // Only the assigned worker can complete the bounty
        assert!(bounty.assigned_to == Some(caller.clone()), "{}", BountyEscrowError::Unauthorized.to_string());
        
        // Only assigned bounties can be completed
        assert!(bounty.status == BountyStatus::Assigned, "{}", BountyEscrowError::InvalidStatus.to_string());
        
        // Transfer reward to worker
        let token: Address = storage::get_token_address(&env);
        token::Client::new(&env, &token).transfer(&env.current_contract_address(), &caller, &bounty.reward_amount);
        
        // Mark as completed
        bounty.status = BountyStatus::Completed;
        
        bounties.set(bounty_id, bounty);
        env.storage().instance().set(&DataKey::Bounties, &bounties);
        
        events::emit_bounty_completed(&env, &caller, bounty_id, &bounty.reward_amount);
    }

    /// Gets a bounty by ID.
    pub fn get_bounty(env: Env, bounty_id: u32) -> Bounty {
        let bounties: Map<u32, Bounty> = env.storage().instance().get(&DataKey::Bounties).unwrap_or(Map::new(&env));
        bounties.get(bounty_id).unwrap_or_else(|| {
            panic!("{}", BountyEscrowError::BountyNotFound.to_string());
        })
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::{Address as _, MockAuth, MockAuthInvoke};
    use soroban_sdk::{token, Address, Env, Symbol};

    fn setup_token(env: &Env, admin: &Address) -> (Address, token::StellarAssetClient<'_>) {
        let token_id = env.register_stellar_asset_contract_v2(admin.clone());
        let sac = token::StellarAssetClient::new(env, &token_id.address());
        (token_id.address(), sac)
    }

    #[test]
    fn test_create_bounty() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);

        let creator = Address::generate(&env);
        let reward = 100;
        let description = Symbol::new(&env, "Complete the task");

        let bounty_id = client.create_bounty(&creator, &reward, &description);

        let bounty = client.get_bounty(bounty_id);
        assert_eq!(bounty.id, bounty_id);
        assert_eq!(bounty.creator, creator);
        assert_eq!(bounty.reward_amount, reward);
        assert_eq!(bounty.description, description);
        assert_eq!(bounty.status, BountyStatus::Open);
        assert_eq!(bounty.assigned_to, None);
    }

    #[test]
    fn test_update_bounty() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);

        let creator = Address::generate(&env);
        let reward = 100;
        let description = Symbol::new(&env, "Complete the task");
        let bounty_id = client.create_bounty(&creator, &reward, &description);

        // Update description
        let new_description = Symbol::new(&env, "Updated task description");
        let update = BountyUpdate {
            description: Some(new_description),
            reward_amount: None,
        };
        client.update_bounty(&creator, bounty_id, update.clone());

        let bounty = client.get_bounty(bounty_id);
        assert_eq!(bounty.description, new_description);
        assert_eq!(bounty.reward_amount, reward); // Should remain unchanged

        // Update reward amount
        let new_reward = 150;
        let update = BountyUpdate {
            description: None,
            reward_amount: Some(new_reward),
        };
        client.update_bounty(&creator, bounty_id, update.clone());

        let bounty = client.get_bounty(bounty_id);
        assert_eq!(bounty.description, new_description); // Should remain unchanged
        assert_eq!(bounty.reward_amount, new_reward); // Should be updated
    }

    #[test]
    fn test_non_creator_cannot_update_bounty() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);

        let creator = Address::generate(&env);
        let other = Address::generate(&env);
        let reward = 100;
        let description = Symbol::new(&env, "Complete the task");
        let bounty_id = client.create_bounty(&creator, &reward, &description);

        let new_description = Symbol::new(&env, "Updated task description");
        let update = BountyUpdate {
            description: Some(new_description),
            reward_amount: None,
        };

        // This should fail because other is not the creator
        client.update_bounty(&other, bounty_id, update);
    }

    #[test]
    fn test_update_assigned_bounty_fails() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);

        let creator = Address::generate(&env);
        let worker = Address::generate(&env);
        let reward = 100;
        let description = Symbol::new(&env, "Complete the task");
        let bounty_id = client.create_bounty(&creator, &reward, &description);

        // Assign the bounty
        client.assign_bounty(&creator, bounty_id, &worker);

        // Try to update the assigned bounty
        let new_description = Symbol::new(&env, "Updated task description");
        let update = BountyUpdate {
            description: Some(new_description),
            reward_amount: None,
        };

        // This should fail because the bounty is no longer open
        client.update_bounty(&creator, bounty_id, update);
    }
}
