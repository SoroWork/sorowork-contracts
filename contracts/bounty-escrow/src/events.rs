use soroban_sdk::{Address, Env, Symbol};
use crate::types::BountyStatus;

pub fn emit_bounty_created(env: &Env, creator: &Address, reward_amount: &i128, description: &Symbol, bounty_id: u32) {
    env.events().publish(
        (Symbol::new(env, "bounty_created"),),
        (creator.clone(), reward_amount.clone(), description.clone(), bounty_id),
    );
}

pub fn emit_bounty_updated(env: &Env, updater: &Address, bounty_id: u32) {
    env.events().publish(
        (Symbol::new(env, "bounty_updated"),),
        (updater.clone(), bounty_id),
    );
}

pub fn emit_bounty_assigned(env: &Env, assigner: &Address, bounty_id: u32, worker: &Address) {
    env.events().publish(
        (Symbol::new(env, "bounty_assigned"),),
        (assigner.clone(), bounty_id, worker.clone()),
    );
}

pub fn emit_bounty_completed(env: &Env, worker: &Address, bounty_id: u32, reward_amount: &i128) {
    env.events().publish(
        (Symbol::new(env, "bounty_completed"),),
        (worker.clone(), bounty_id, reward_amount.clone()),
    );
}
