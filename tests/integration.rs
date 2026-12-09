use soroban_sdk::{Address, Bytes, Env};
use sorowork_contracts::bounty_escrow::{Client, CreateBountyArgs, SubmitWorkArgs};

mod test_utils {
    pub use sorowork_contracts::bounty_escrow::test_utils::*;
}

#[test]
fn test_concurrent_bounty_submissions() {
    let (env, creator, worker1) = test_utils::setup_env();
    let (token_id, _) = test_utils::create_test_token(&env, &creator);
    
    // Create a bounty
    let client = Client::new(&env, &env.register_contract(None, ()));
    let task_id = client.create_bounty(&CreateBountyArgs {
        creator: creator.clone(),
        token: token_id.clone(),
        amount: 1000,
        description: Bytes::from_slice(&env, b"Clean up trash"),
    });
    
    // Assign worker1 to the bounty
    client.assign_contributor(&creator, &task_id, &worker1);
    
    // Create a second worker
    let worker2 = Address::generate(&env);
    
    // Submit work from both workers concurrently
    let env1 = env.clone();
    let env2 = env.clone();
    let worker1_clone = worker1.clone();
    let worker2_clone = worker2.clone();
    let task_id_clone = task_id.clone();
    let evidence1 = test_utils::sample_evidence(&env);
    let evidence2 = test_utils::sample_evidence(&env);
    
    let thread1 = std::thread::spawn(move || {
        let client = Client::new(&env1, &env1.register_contract(None, ()));
        client.submit_work(&SubmitWorkArgs {
            contributor: worker1_clone,
            task_id: task_id_clone,
            evidence_hash: evidence1,
        });
    });
    
    let thread2 = std::thread::spawn(move || {
        let client = Client::new(&env2, &env2.register_contract(None, ()));
        client.submit_work(&SubmitWorkArgs {
            contributor: worker2_clone,
            task_id: task_id_clone,
            evidence_hash: evidence2,
        });
    });
    
    // Wait for both threads to complete
    thread1.join().unwrap();
    thread2.join().unwrap();
    
    // Verify only one submission was successful
    let submissions = client.get_submissions(&task_id);
    assert_eq!(submissions.len(), 1);
    
    // Verify the successful submission is either worker1 or worker2
    assert!(
        submissions[0].contributor == worker1 || submissions[0].contributor == worker2,
        "Submission should be from either worker1 or worker2"
    );
}
