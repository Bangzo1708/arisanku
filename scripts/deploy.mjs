import * as StellarSdk from '@stellar/stellar-sdk';
import fs from 'node:fs';
const RPC='https://soroban-rpc.testnet.stellar.gateway.fm';
const server=new StellarSdk.rpc.Server(RPC);
const kp=StellarSdk.Keypair.random();
console.log('deployer',kp.publicKey());
let r=await fetch(`https://friendbot.stellar.org?addr=${kp.publicKey()}`);
console.log('friendbot',r.status);
await new Promise(s=>setTimeout(s,4000));
const wasm=fs.readFileSync(process.argv[2]);
async function send(op, signers=[kp]){
  const acct=await server.getAccount(kp.publicKey());
  let tx=new StellarSdk.TransactionBuilder(acct,{fee:'1000000',networkPassphrase:StellarSdk.Networks.TESTNET}).addOperation(op).setTimeout(120).build();
  tx=await server.prepareTransaction(tx);
  tx.sign(...signers);
  const res=await server.sendTransaction(tx);
  console.log('tx',res.hash,res.status);
  let g; for(let i=0;i<30;i++){ await new Promise(s=>setTimeout(s,2000)); g=await server.getTransaction(res.hash); if(g.status!=='NOT_FOUND') break; }
  console.log('final',g.status);
  if(g.status!=='SUCCESS') throw new Error(JSON.stringify(g).slice(0,800));
  return g;
}
// upload wasm
const up=await send(StellarSdk.Operation.uploadContractWasm({wasm}));
console.log('returnValue',typeof up.returnValue,up.returnValue?.constructor?.name, JSON.stringify(up.returnValue).slice(0,300)); const native=StellarSdk.scValToNative(up.returnValue); const wasmHash=Buffer.from(native).toString('hex');
console.log('wasmHash',wasmHash);
// create contract
const salt=StellarSdk.hash(Buffer.from('arisanku-v1'));
const cr=await send(StellarSdk.Operation.createCustomContract({address:new StellarSdk.Address(kp.publicKey()),wasmHash:Buffer.from(wasmHash,'hex'),salt}));
const contractId=StellarSdk.Address.fromScVal(cr.returnValue).toString();
console.log('CONTRACT_ID',contractId);
fs.writeFileSync(process.argv[3],JSON.stringify({contractId,wasmHash,deployer:kp.publicKey(),secret:kp.secret(),uploadTx:up.txHash||null,createTx:cr.txHash||null},null,2));
