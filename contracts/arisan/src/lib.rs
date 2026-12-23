#![no_std]
//! ArisanKu — rotating savings (arisan) escrow on Stellar.
//!
//! An arisan is the savings circle used across Indonesia: every member puts
//! the same amount into a pot each round, and each round one member takes
//! the whole pot, until everyone has had a turn. Traditionally one person
//! holds all the cash, so the group runs on trust alone — and when the
//! holder disappears, so does the money.
//!
//! ArisanKu removes the cash holder. Contributions go into this Soroban
//! contract, the pot is released automatically to the round's recipient the
//! moment the last member pays, and if a round misses its deadline anyone
//! can trigger a full refund of that round's contributions. Nobody — not
//! even the organizer — can touch the pot in between.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, Env,
    String, Vec,
};

pub const STATUS_ACTIVE: u32 = 0;
pub const STATUS_FINISHED: u32 = 1;
pub const STATUS_CANCELLED: u32 = 2;

const MAX_MEMBERS: u32 = 50;
const TTL_THRESHOLD: u32 = 100_000;
const TTL_EXTEND: u32 = 500_000;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    GroupNotFound = 1,
    NotActive = 2,
    InvalidMembers = 3,
    DuplicateMember = 4,
    InvalidContribution = 5,
    NotMember = 6,
    AlreadyPaid = 7,
    RoundNotExpired = 8,
    InvalidDuration = 9,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub name: String,
    pub organizer: Address,
    pub token: Address,
    /// Amount every member pays each round, in the token's smallest unit.
    pub contribution: i128,
    /// Members in payout order: round `r` pays `members[r]`.
    pub members: Vec<Address>,
    /// Current round, 0-based. Equals members.len() when finished.
    pub round: u32,
    /// How many members have paid in the current round.
    pub paid_count: u32,
    pub round_started_at: u64,
    pub round_duration_secs: u64,
    pub status: u32,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    NextGroupId,
    Group(u64),
    Paid(u64, u32, Address),
}

#[contractevent]
pub struct GroupCreated {
    #[topic]
    pub group_id: u64,
    pub organizer: Address,
    pub members: u32,
    pub contribution: i128,
}

#[contractevent]
pub struct ContributionPaid {
    #[topic]
    pub group_id: u64,
    #[topic]
    pub member: Address,
    pub round: u32,
    pub amount: i128,
}

#[contractevent]
pub struct PotReleased {
    #[topic]
    pub group_id: u64,
    #[topic]
    pub recipient: Address,
    pub round: u32,
    pub amount: i128,
}

#[contractevent]
pub struct RoundRefunded {
    #[topic]
    pub group_id: u64,
    pub round: u32,
    pub refunded_members: u32,
}

#[contract]
pub struct ArisanKu;

#[contractimpl]
impl ArisanKu {
    /// Create a savings circle. `members` is the payout order.
    /// The organizer authorizes creation but never holds the pot.
    pub fn create_group(
        env: Env,
        organizer: Address,
        name: String,
        token: Address,
        contribution: i128,
        members: Vec<Address>,
        round_duration_secs: u64,
    ) -> Result<u64, Error> {
        organizer.require_auth();
        let n = members.len();
        if n < 2 || n > MAX_MEMBERS {
            return Err(Error::InvalidMembers);
        }
        if contribution <= 0 {
            return Err(Error::InvalidContribution);
        }
        if round_duration_secs == 0 {
            return Err(Error::InvalidDuration);
        }
        for i in 0..n {
            for j in (i + 1)..n {
                if members.get(i).unwrap() == members.get(j).unwrap() {
                    return Err(Error::DuplicateMember);
                }
            }
        }

        let group_id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextGroupId)
            .unwrap_or(0);
        let group = Group {
            name,
            organizer: organizer.clone(),
            token,
            contribution,
            members,
            round: 0,
            paid_count: 0,
            round_started_at: env.ledger().timestamp(),
            round_duration_secs,
            status: STATUS_ACTIVE,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Group(group_id), &group);
        env.storage()
            .instance()
            .set(&DataKey::NextGroupId, &(group_id + 1));
        extend_ttls(&env, group_id);

        GroupCreated {
            group_id,
            organizer,
            members: n,
            contribution,
        }
        .publish(&env);
        Ok(group_id)
    }

    /// Pay this round's contribution into escrow. When the last member
    /// pays, the whole pot is released to this round's recipient in the
    /// same transaction and the next round starts.
    pub fn contribute(env: Env, member: Address, group_id: u64) -> Result<(), Error> {
        member.require_auth();
        let mut group = load_group(&env, group_id)?;
        if group.status != STATUS_ACTIVE {
            return Err(Error::NotActive);
        }
        if !group.members.contains(&member) {
            return Err(Error::NotMember);
        }
        let paid_key = DataKey::Paid(group_id, group.round, member.clone());
        if env.storage().persistent().has(&paid_key) {
            return Err(Error::AlreadyPaid);
        }

        let token_client = token::Client::new(&env, &group.token);
        token_client.transfer(
            &member,
            &env.current_contract_address(),
            &group.contribution,
        );
        env.storage().persistent().set(&paid_key, &true);
        group.paid_count += 1;

        ContributionPaid {
            group_id,
            member,
            round: group.round,
            amount: group.contribution,
        }
        .publish(&env);

        if group.paid_count == group.members.len() {
            let recipient = group.members.get(group.round).unwrap();
            let pot = group.contribution * group.members.len() as i128;
            token_client.transfer(&env.current_contract_address(), &recipient, &pot);
            PotReleased {
                group_id,
                recipient,
                round: group.round,
                amount: pot,
            }
            .publish(&env);
            group.round += 1;
            group.paid_count = 0;
            group.round_started_at = env.ledger().timestamp();
            if group.round == group.members.len() {
                group.status = STATUS_FINISHED;
            }
        }
        save_group(&env, group_id, &group);
        Ok(())
    }

    /// Safety valve: if a round misses its deadline because someone never
    /// paid, anyone can refund every contribution of the current round and
    /// cancel the group. Money is never stuck in escrow.
    pub fn refund_expired_round(env: Env, group_id: u64) -> Result<u32, Error> {
        let mut group = load_group(&env, group_id)?;
        if group.status != STATUS_ACTIVE {
            return Err(Error::NotActive);
        }
        let deadline = group.round_started_at + group.round_duration_secs;
        if env.ledger().timestamp() <= deadline {
            return Err(Error::RoundNotExpired);
        }
        let token_client = token::Client::new(&env, &group.token);
        let mut refunded = 0u32;
        for member in group.members.iter() {
            let paid_key = DataKey::Paid(group_id, group.round, member.clone());
            if env.storage().persistent().has(&paid_key) {
                token_client.transfer(
                    &env.current_contract_address(),
                    &member,
                    &group.contribution,
                );
                env.storage().persistent().remove(&paid_key);
                refunded += 1;
            }
        }
        group.status = STATUS_CANCELLED;
        group.paid_count = 0;
        save_group(&env, group_id, &group);
        RoundRefunded {
            group_id,
            round: group.round,
            refunded_members: refunded,
        }
        .publish(&env);
        Ok(refunded)
    }

    pub fn get_group(env: Env, group_id: u64) -> Result<Group, Error> {
        load_group(&env, group_id)
    }

    pub fn has_paid(env: Env, group_id: u64, member: Address) -> Result<bool, Error> {
        let group = load_group(&env, group_id)?;
        Ok(env
            .storage()
            .persistent()
            .has(&DataKey::Paid(group_id, group.round, member)))
    }

    /// Who receives the pot this round, and how big it is.
    pub fn current_pot(env: Env, group_id: u64) -> Result<(Address, i128), Error> {
        let group = load_group(&env, group_id)?;
        if group.status != STATUS_ACTIVE {
            return Err(Error::NotActive);
        }
        Ok((
            group.members.get(group.round).unwrap(),
            group.contribution * group.members.len() as i128,
        ))
    }

    pub fn group_count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::NextGroupId)
            .unwrap_or(0)
    }
}

fn load_group(env: &Env, group_id: u64) -> Result<Group, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Group(group_id))
        .ok_or(Error::GroupNotFound)
}

fn save_group(env: &Env, group_id: u64, group: &Group) {
    env.storage()
        .persistent()
        .set(&DataKey::Group(group_id), group);
    extend_ttls(env, group_id);
}

fn extend_ttls(env: &Env, group_id: u64) {
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND);
    env.storage().persistent().extend_ttl(
        &DataKey::Group(group_id),
        TTL_THRESHOLD,
        TTL_EXTEND,
    );
}

mod test;
