#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token, vec, Address, Env, String,
};

struct Fixture {
    env: Env,
    client: ArisanKuClient<'static>,
    token_id: Address,
    organizer: Address,
    members: Vec<Address>,
}

fn setup(member_count: u32, contribution: i128, duration: u64) -> (Fixture, u64) {
    let env = Env::default();
    env.mock_all_auths();
    let organizer = Address::generate(&env);
    let token_admin = Address::generate(&env);
    let token_id = env
        .register_stellar_asset_contract_v2(token_admin.clone())
        .address();
    let asset = token::StellarAssetClient::new(&env, &token_id);
    let mut members = Vec::new(&env);
    for _ in 0..member_count {
        let m = Address::generate(&env);
        asset.mint(&m, &(contribution * member_count as i128));
        members.push_back(m);
    }
    let contract_id = env.register(ArisanKu, ());
    let client = ArisanKuClient::new(&env, &contract_id);
    let group_id = client.create_group(
        &organizer,
        &String::from_str(&env, "Arisan Ibu-Ibu RT 05"),
        &token_id,
        &contribution,
        &members,
        &duration,
    );
    (
        Fixture {
            env,
            client,
            token_id,
            organizer,
            members,
        },
        group_id,
    )
}

fn balance(f: &Fixture, who: &Address) -> i128 {
    token::Client::new(&f.env, &f.token_id).balance(who)
}

#[test]
fn full_circle_everyone_gets_the_pot_once() {
    let (f, gid) = setup(3, 100, 3600);
    // Each member starts with 300, pays 100 x 3 rounds, receives 300 once.
    for round in 0..3u32 {
        let (recipient, pot) = f.client.current_pot(&gid);
        assert_eq!(pot, 300);
        assert_eq!(recipient, f.members.get(round).unwrap());
        for m in f.members.iter() {
            f.client.contribute(&m, &gid);
        }
    }
    let group = f.client.get_group(&gid);
    assert_eq!(group.status, STATUS_FINISHED);
    assert_eq!(group.round, 3);
    for m in f.members.iter() {
        assert_eq!(balance(&f, &m), 300);
    }
}

#[test]
fn pot_releases_only_when_everyone_paid() {
    let (f, gid) = setup(3, 100, 3600);
    let first = f.members.get(0).unwrap();
    f.client.contribute(&f.members.get(1).unwrap(), &gid);
    f.client.contribute(&f.members.get(2).unwrap(), &gid);
    // Recipient has not paid yet: no pot yet (300 start - 0 paid).
    assert_eq!(balance(&f, &first), 300);
    f.client.contribute(&first, &gid);
    // Paid 100, received the 300 pot.
    assert_eq!(balance(&f, &first), 500);
}

#[test]
fn double_payment_and_non_member_rejected() {
    let (f, gid) = setup(2, 50, 3600);
    let m = f.members.get(0).unwrap();
    f.client.contribute(&m, &gid);
    assert_eq!(
        f.client.try_contribute(&m, &gid),
        Err(Ok(Error::AlreadyPaid))
    );
    let outsider = Address::generate(&f.env);
    assert_eq!(
        f.client.try_contribute(&outsider, &gid),
        Err(Ok(Error::NotMember))
    );
}

#[test]
fn expired_round_refunds_everyone() {
    let (f, gid) = setup(3, 100, 60);
    f.client.contribute(&f.members.get(0).unwrap(), &gid);
    f.client.contribute(&f.members.get(1).unwrap(), &gid);
    // Not expired yet.
    assert_eq!(
        f.client.try_refund_expired_round(&gid),
        Err(Ok(Error::RoundNotExpired))
    );
    f.env.ledger().with_mut(|l| l.timestamp += 61);
    let refunded = f.client.refund_expired_round(&gid);
    assert_eq!(refunded, 2);
    assert_eq!(balance(&f, &f.members.get(0).unwrap()), 300);
    assert_eq!(balance(&f, &f.members.get(1).unwrap()), 300);
    assert_eq!(f.client.get_group(&gid).status, STATUS_CANCELLED);
}

#[test]
fn invalid_group_rejected() {
    let env = Env::default();
    env.mock_all_auths();
    let organizer = Address::generate(&env);
    let token_id = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let contract_id = env.register(ArisanKu, ());
    let client = ArisanKuClient::new(&env, &contract_id);
    let solo = vec![&env, Address::generate(&env)];
    assert_eq!(
        client.try_create_group(
            &organizer,
            &String::from_str(&env, "Solo"),
            &token_id,
            &100,
            &solo,
            &3600,
        ),
        Err(Ok(Error::InvalidMembers))
    );
    let dup_member = Address::generate(&env);
    let dup = vec![&env, dup_member.clone(), dup_member];
    assert_eq!(
        client.try_create_group(
            &organizer,
            &String::from_str(&env, "Dup"),
            &token_id,
            &100,
            &dup,
            &3600,
        ),
        Err(Ok(Error::DuplicateMember))
    );
    let _ = organizer;
}
