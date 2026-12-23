# ArisanKu — rotating savings without a cash holder, on Stellar

**Arisan** is the savings circle used by tens of millions of people across
Indonesia: every member puts the same amount into a pot each round, and each
round one member takes the whole pot, until everyone has had a turn. It is
how neighbours fund school fees, motorbikes, weddings and small businesses
without a bank loan.

It also runs entirely on trust. One person — the organizer — collects and
holds everyone's cash. When that person disappears, so does the money.
"Arisan bodong" (fraudulent arisan) is a recurring headline in Indonesia.

**ArisanKu removes the cash holder.** Contributions go into a Soroban smart
contract on Stellar. The pot is released automatically to the round's
recipient the moment the last member pays. If a round misses its deadline,
anyone can trigger a full refund of that round's contributions — money is
never stuck, and nobody, not even the organizer, can touch the pot in
between.

Built for **Stellar Hacks: Full Orbit** (Dec 2026).

## Live on Stellar testnet

| | |
|---|---|
| Contract ID | `CD2JLJM4VW2G6JLKNNIFP2WBQNJZOIDKZG62O53HV5M2RI55RJJZ4C7M` |
| WASM upload tx | `044b05d356d79e9465de707b99c20a7140d57953c932c991beb9196f633a87ff` |
| Contract create tx | `edc0accff8c55f83b2e0615814256cd2379c61413b4954631b0c4abe98ef1d9f` |
| Demo group created | tx `c25e497e11a26db437ded2cd04e65d9a76016a718500cc357e1e507518c7ed6f` |
| Demo contributions (3 × 10 XLM) | `52b58a18…3fd`, `714019b5…31f`, `cdf88ce2…3f4` (pot auto-released to Sari) |

Verify on [stellar.expert testnet explorer](https://stellar.expert/explorer/testnet/contract/CD2JLJM4VW2G6JLKNNIFP2WBQNJZOIDKZG62O53HV5M2RI55RJJZ4C7M).

## How to run (< 10 minutes)

Prerequisites: Rust + `wasm32v1-none` target, Stellar CLI, Node 20+.

```sh
# 1. Run the contract tests (5 tests: full circle, pot release,
#    double-pay rejection, expired-round refund, invalid groups)
cargo test

# 2. Build the contract
stellar contract build

# 3. Run the live testnet demo against the deployed contract.
#    It creates 4 Friendbot-funded accounts, opens a 3-member arisan
#    (10 XLM each), everyone contributes, and the 30 XLM pot is
#    released automatically to the first recipient.
npm install
CONTRACT_ID=CD2JLJM4VW2G6JLKNNIFP2WBQNJZOIDKZG62O53HV5M2RI55RJJZ4C7M node scripts/demo.mjs
```

To deploy your own instance: `node scripts/deploy.mjs target/wasm32v1-none/release/arisan.wasm deploy.json`
(generates a testnet keypair, funds it via Friendbot, uploads + creates the
contract, prints the new contract ID). RPC endpoint is configurable via
`RPC_URL`; the default is a public testnet RPC.

## How it works

```mermaid
sequenceDiagram
    participant O as Organizer
    participant C as ArisanKu contract
    participant M as Members (Sari, Budi, Dewi)
    O->>C: create_group(members in payout order, contribution, round deadline)
    M->>C: contribute() each round (token transfer into escrow)
    Note over C: last member pays
    C->>M: pot auto-released to this round's recipient
    Note over C: deadline missed instead?
    M->>C: refund_expired_round() — anyone can call
    C->>M: every contribution of the round refunded, group cancelled
```

Contract API (`contracts/arisan/src/lib.rs`):

- `create_group(organizer, name, token, contribution, members, round_duration_secs) -> group_id`
  — 2–50 members, payout order = member order, duplicates rejected.
- `contribute(member, group_id)` — pays this round's contribution into
  escrow; on the final payment the pot is released in the same transaction
  and the next round starts. Double payment and non-members are rejected.
- `refund_expired_round(group_id)` — after the round deadline, refunds all
  contributions of the incomplete round and cancels the group.
- `get_group`, `has_paid`, `current_pot`, `group_count` — read-only views
  for wallets/UIs. Events: `GroupCreated`, `ContributionPaid`,
  `PotReleased`, `RoundRefunded`.

Works with any SEP-41 token: native XLM today, a rupiah stablecoin
tomorrow — the amounts arisan groups actually think in.

## Why Stellar

Arisan contributions are small and frequent, so fees must be near zero and
settlement instant; members are often unbanked but have phones. Stellar's
low fees, 5-second finality, built-in stablecoins and Soroban escrow fit
exactly. The same contract also serves migrant-worker savings circles
(TKI/TKW communities run arisan across borders) with no cash courier.

## Honest status / roadmap

Working now: full contract + tests, deployed on testnet, end-to-end demo
script. Not yet built: a member-facing wallet UI (Freighter/Varial
integration), randomized draw order (today payout order is set at creation,
which many real arisan groups also do), and mainnet deployment. The
contract is unaudited — testnet only for now.

## License

MIT
