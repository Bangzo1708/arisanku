// ArisanKu end-to-end demo on Stellar TESTNET (free, Friendbot-funded).
// Usage: npm install && CONTRACT_ID=C... node scripts/demo.mjs
import * as StellarSdk from '@stellar/stellar-sdk';
const RPC = process.env.RPC_URL || 'https://soroban-rpc.testnet.stellar.gateway.fm';
const CONTRACT_ID = process.env.CONTRACT_ID;
if (!CONTRACT_ID) { console.error('Set CONTRACT_ID'); process.exit(1); }
const TOKEN = process.env.TOKEN || 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC'; // native XLM SAC, testnet
const server = new StellarSdk.rpc.Server(RPC);
const contract = new StellarSdk.Contract(CONTRACT_ID);
const addr = (kp) => new StellarSdk.Address(kp.publicKey()).toScVal();
async function funded(name) {
  const kp = StellarSdk.Keypair.random();
  const r = await fetch(`https://friendbot.stellar.org?addr=${kp.publicKey()}`);
  console.log(name, kp.publicKey(), 'friendbot', r.status);
  await new Promise(s => setTimeout(s, 3000));
  return kp;
}
async function invoke(source, fn, ...args) {
  const acct = await server.getAccount(source.publicKey());
  let tx = new StellarSdk.TransactionBuilder(acct, { fee: '1000000', networkPassphrase: StellarSdk.Networks.TESTNET })
    .addOperation(contract.call(fn, ...args)).setTimeout(120).build();
  tx = await server.prepareTransaction(tx);
  tx.sign(source);
  const res = await server.sendTransaction(tx);
  let g;
  for (let i = 0; i < 30; i++) { await new Promise(s => setTimeout(s, 2000)); g = await server.getTransaction(res.hash); if (g.status !== 'NOT_FOUND') break; }
  console.log(fn, 'tx', res.hash, g.status);
  if (g.status !== 'SUCCESS') throw new Error(fn + ' failed');
  return StellarSdk.scValToNative(g.returnValue);
}
async function balance(kp) {
  const token = new StellarSdk.Contract(TOKEN);
  const acct = await server.getAccount(kp.publicKey());
  const tx = new StellarSdk.TransactionBuilder(acct, { fee: '100', networkPassphrase: StellarSdk.Networks.TESTNET })
    .addOperation(token.call('balance', addr(kp))).setTimeout(60).build();
  const sim = await server.simulateTransaction(tx);
  return StellarSdk.scValToNative(sim.result.retval);
}
const organizer = await funded('Organizer');
const sari = await funded('Sari'), budi = await funded('Budi'), dewi = await funded('Dewi');
const members = StellarSdk.xdr.ScVal.scvVec([sari, budi, dewi].map(addr));
const gid = await invoke(organizer, 'create_group', addr(organizer),
  StellarSdk.nativeToScVal('Arisan RT 05', { type: 'string' }),
  new StellarSdk.Address(TOKEN).toScVal(),
  StellarSdk.nativeToScVal(100_000_000n, { type: 'i128' }), // 10 XLM
  members, StellarSdk.nativeToScVal(604800n, { type: 'u64' }));
console.log('Group id', gid.toString(), '- pot 30 XLM, round 0 pays Sari');
for (const [name, kp] of [['Sari', sari], ['Budi', budi], ['Dewi', dewi]]) {
  console.log(name, 'contributes 10 XLM...');
  await invoke(kp, 'contribute', addr(kp), StellarSdk.nativeToScVal(gid, { type: 'u64' }));
}
console.log('Pot auto-released to Sari. Balances (XLM):');
for (const [name, kp] of [['Sari', sari], ['Budi', budi], ['Dewi', dewi]])
  console.log(name, Number(await balance(kp)) / 1e7);
console.log('Group state:', JSON.stringify(await invoke(organizer, 'get_group', StellarSdk.nativeToScVal(gid, { type: 'u64' })), (k, v) => typeof v === 'bigint' ? v.toString() : v, 2));
