// components/ContractPanel.tsx — Smart contract interface panel.
//
// Three sections:
//   1. Code Editor — write assembly, validate, set gas limit, deploy
//   2. Contract Viewer — load a deployed contract by address, view code/storage, call/dry-run
//   3. Execution Trace — shows the last execution result (trace, stack, storage changes)

import { useState, useCallback } from 'react';
import {
  parseProgram,
  deployContract,
  callContract,
  getContract,
  executeContract,
} from '../api/client';
import { useWebSocket } from '../hooks/useWebSocket';
import type {
  ContractResponse,
  ExecutionResult,
  ParseResponse,
  WebSocketEvent,
} from '../types';

// Example contracts shown as presets in the code editor
const PRESETS: Record<string, string> = {
  Counter: `# Increments counter on each call
SLOAD counter
PUSH 1
ADD
SSTORE counter
HALT`,
  Crowdfund: `# Tracks total funds, checks against goal
SLOAD initialized
PUSH 0
GT
JUMPIF add_funds

PUSH 10000
SSTORE goal
PUSH 0
SSTORE total
PUSH 1
SSTORE initialized
HALT

add_funds:
SLOAD total
CALLVALUE
ADD
SSTORE total
HALT`,
};

export function ContractPanel({ walletAddress }: { walletAddress: string | null }) {
  // Code Editor state
  const [code, setCode] = useState(PRESETS.Counter);
  const [gasLimit, setGasLimit] = useState('1000');
  const [deployAmount, setDeployAmount] = useState('0');
  const [parseResult, setParseResult] = useState<ParseResponse | null>(null);
  const [deployStatus, setDeployStatus] = useState<string | null>(null);
  const [deployLoading, setDeployLoading] = useState(false);

  // Contract Viewer state
  const [contractAddress, setContractAddress] = useState('');
  const [contract, setContract] = useState<ContractResponse | null>(null);
  const [contractError, setContractError] = useState<string | null>(null);
  const [callLoading, setCallLoading] = useState(false);
  const [callAmount, setCallAmount] = useState('0');

  // Execution Trace state
  const [execResult, setExecResult] = useState<ExecutionResult | null>(null);

  // Refresh contract on new_block or contract events
  const refreshContract = useCallback(async () => {
    if (!contractAddress) return;
    try {
      const data = await getContract(contractAddress);
      setContract(data);
      setContractError(null);
    } catch {
      // Contract may not exist yet
    }
  }, [contractAddress]);

  useWebSocket({
    onMessage: (event: WebSocketEvent) => {
      if (
        event.type === 'new_block' ||
        event.type === 'contract_deployed' ||
        event.type === 'contract_called'
      ) {
        refreshContract();
      }
    },
  });

  // ── Code Editor handlers ─────────────────────────────────────────────────

  const handleValidate = async () => {
    try {
      const result = await parseProgram(code);
      setParseResult(result);
    } catch (e) {
      setParseResult({
        valid: false,
        opcode_count: 0,
        estimated_gas: 0,
        error: e instanceof Error ? e.message : 'Validation failed',
      });
    }
  };

  const handleDeploy = async () => {
    if (!walletAddress) {
      setDeployStatus('Create a wallet first (Transactions tab)');
      return;
    }
    setDeployLoading(true);
    setDeployStatus(null);
    try {
      const result = await deployContract(
        walletAddress,
        code,
        parseInt(gasLimit) || 1000,
        parseFloat(deployAmount) || 0,
      );
      setDeployStatus(`Deploy tx submitted: ${result.id} — mine a block to execute it`);
    } catch (e) {
      setDeployStatus(`Error: ${e instanceof Error ? e.message : 'unknown'}`);
    } finally {
      setDeployLoading(false);
    }
  };

  // ── Contract Viewer handlers ──────────────────────────────────────────────

  const handleLoadContract = async () => {
    if (!contractAddress) return;
    try {
      const data = await getContract(contractAddress);
      setContract(data);
      setContractError(null);
    } catch (e) {
      setContract(null);
      setContractError(e instanceof Error ? e.message : 'Contract not found');
    }
  };

  const handleCall = async () => {
    if (!walletAddress) {
      setContractError('Create a wallet first (Transactions tab)');
      return;
    }
    if (!contractAddress) return;
    setCallLoading(true);
    try {
      const result = await callContract(
        walletAddress,
        contractAddress,
        parseInt(gasLimit) || 1000,
        parseFloat(callAmount) || 0,
      );
      setContractError(null);
      setDeployStatus(`Call tx submitted: ${result.id} — mine a block to execute it`);
    } catch (e) {
      setContractError(`Error: ${e instanceof Error ? e.message : 'unknown'}`);
    } finally {
      setCallLoading(false);
    }
  };

  const handleDryRun = async () => {
    if (!contractAddress) return;
    try {
      const result = await executeContract(
        contractAddress,
        walletAddress ?? 'anonymous',
        parseInt(gasLimit) || 1000,
        Math.round((parseFloat(callAmount) || 0) * 100),
      );
      setExecResult(result);
      setContractError(null);
    } catch (e) {
      setContractError(`Dry run error: ${e instanceof Error ? e.message : 'unknown'}`);
    }
  };

  return (
    <div className="flex flex-col h-full space-y-4 overflow-y-auto">
      <h2 className="text-lg font-semibold text-slate-200">Smart Contracts</h2>

      {/* ── Code Editor ────────────────────────────────────────────────── */}
      <div className="bg-slate-800 rounded-lg p-4 space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-medium text-slate-300">Code Editor</h3>
          <div className="flex gap-2">
            {Object.keys(PRESETS).map((name) => (
              <button
                key={name}
                onClick={() => {
                  setCode(PRESETS[name]);
                  setParseResult(null);
                }}
                className="text-xs bg-slate-700 hover:bg-slate-600 text-slate-300 px-2 py-1 rounded transition-colors"
              >
                {name}
              </button>
            ))}
          </div>
        </div>

        <textarea
          value={code}
          onChange={(e) => {
            setCode(e.target.value);
            setParseResult(null);
          }}
          rows={8}
          spellCheck={false}
          className="w-full bg-slate-900 text-emerald-400 text-xs font-mono px-3 py-2 rounded border border-slate-600 focus:border-blue-500 focus:outline-none resize-y"
        />

        <div className="flex gap-3 items-end">
          <div className="flex-1">
            <label className="text-xs text-slate-400 block mb-1">Gas Limit</label>
            <input
              type="number"
              value={gasLimit}
              onChange={(e) => setGasLimit(e.target.value)}
              className="w-full bg-slate-700 text-slate-200 text-sm px-3 py-1.5 rounded border border-slate-600 focus:border-blue-500 focus:outline-none"
            />
          </div>
          <div className="flex-1">
            <label className="text-xs text-slate-400 block mb-1">Initial Tokens</label>
            <input
              type="number"
              value={deployAmount}
              onChange={(e) => setDeployAmount(e.target.value)}
              min="0"
              step="0.01"
              className="w-full bg-slate-700 text-slate-200 text-sm px-3 py-1.5 rounded border border-slate-600 focus:border-blue-500 focus:outline-none"
            />
          </div>
          <button
            onClick={handleValidate}
            className="text-xs bg-slate-600 hover:bg-slate-500 text-white px-3 py-2 rounded transition-colors"
          >
            Validate
          </button>
          <button
            onClick={handleDeploy}
            disabled={deployLoading}
            className="text-xs bg-purple-600 hover:bg-purple-500 disabled:bg-slate-600 text-white px-3 py-2 rounded transition-colors"
          >
            {deployLoading ? 'Deploying...' : 'Deploy'}
          </button>
        </div>

        {/* Validation result */}
        {parseResult && (
          <div
            className={`text-xs p-2 rounded ${
              parseResult.valid
                ? 'bg-emerald-900/30 text-emerald-400'
                : 'bg-red-900/30 text-red-400'
            }`}
          >
            {parseResult.valid
              ? `Valid: ${parseResult.opcode_count} opcodes, ~${parseResult.estimated_gas} gas`
              : `Invalid: ${parseResult.error}`}
          </div>
        )}

        {/* Deploy status */}
        {deployStatus && (
          <p
            className={`text-xs ${
              deployStatus.startsWith('Error') ? 'text-red-400' : 'text-emerald-400'
            }`}
          >
            {deployStatus}
          </p>
        )}
      </div>

      {/* ── Contract Viewer ────────────────────────────────────────────── */}
      <div className="bg-slate-800 rounded-lg p-4 space-y-3">
        <h3 className="text-sm font-medium text-slate-300">Contract Viewer</h3>

        <div className="flex gap-2">
          <input
            type="text"
            value={contractAddress}
            onChange={(e) => setContractAddress(e.target.value)}
            placeholder="Contract address..."
            className="flex-1 bg-slate-700 text-slate-200 text-xs font-mono px-3 py-2 rounded border border-slate-600 focus:border-blue-500 focus:outline-none"
          />
          <button
            onClick={handleLoadContract}
            className="text-xs bg-blue-600 hover:bg-blue-500 text-white px-3 py-2 rounded transition-colors"
          >
            Load
          </button>
        </div>

        {contractError && <p className="text-xs text-red-400">{contractError}</p>}

        {contract && (
          <div className="space-y-3">
            {/* Contract info */}
            <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
              <div className="text-slate-400">Address</div>
              <div className="font-mono text-emerald-400 break-all">{contract.address}</div>
              <div className="text-slate-400">Deployer</div>
              <div className="font-mono text-slate-300 break-all">{contract.deployer}</div>
              <div className="text-slate-400">Balance</div>
              <div className="text-slate-300">{(contract.balance / 100).toFixed(2)} tokens</div>
            </div>

            {/* Contract code */}
            <div>
              <div className="text-xs text-slate-400 mb-1">Code</div>
              <pre className="text-xs font-mono text-emerald-400 bg-slate-900 p-2 rounded overflow-x-auto">
                {contract.code}
              </pre>
            </div>

            {/* Storage */}
            <div>
              <div className="text-xs text-slate-400 mb-1">Storage</div>
              {Object.keys(contract.storage).length === 0 ? (
                <p className="text-xs text-slate-500 italic">Empty</p>
              ) : (
                <div className="bg-slate-900 rounded p-2 space-y-1">
                  {Object.entries(contract.storage).map(([key, value]) => (
                    <div key={key} className="flex justify-between text-xs font-mono">
                      <span className="text-slate-400">{key}</span>
                      <span className="text-blue-400">{value}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* Call controls */}
            <div className="flex gap-2 items-end">
              <div className="flex-1">
                <label className="text-xs text-slate-400 block mb-1">Send Tokens</label>
                <input
                  type="number"
                  value={callAmount}
                  onChange={(e) => setCallAmount(e.target.value)}
                  min="0"
                  step="0.01"
                  className="w-full bg-slate-700 text-slate-200 text-sm px-3 py-1.5 rounded border border-slate-600 focus:border-blue-500 focus:outline-none"
                />
              </div>
              <button
                onClick={handleCall}
                disabled={callLoading}
                className="text-xs bg-purple-600 hover:bg-purple-500 disabled:bg-slate-600 text-white px-3 py-2 rounded transition-colors"
              >
                {callLoading ? 'Calling...' : 'Call'}
              </button>
              <button
                onClick={handleDryRun}
                className="text-xs bg-slate-600 hover:bg-slate-500 text-white px-3 py-2 rounded transition-colors"
              >
                Dry Run
              </button>
            </div>
          </div>
        )}
      </div>

      {/* ── Execution Trace ────────────────────────────────────────────── */}
      {execResult && (
        <div className="bg-slate-800 rounded-lg p-4 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-medium text-slate-300">Execution Trace</h3>
            <span
              className={`text-xs px-2 py-0.5 rounded ${
                execResult.success
                  ? 'bg-emerald-900/30 text-emerald-400'
                  : 'bg-red-900/30 text-red-400'
              }`}
            >
              {execResult.success ? 'Success' : 'Failed'}
            </span>
          </div>

          <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
            <div className="text-slate-400">Gas Used</div>
            <div className="text-slate-300">{execResult.gas_used}</div>
            {execResult.error && (
              <>
                <div className="text-slate-400">Error</div>
                <div className="text-red-400">{execResult.error}</div>
              </>
            )}
          </div>

          {/* Return stack */}
          {execResult.return_stack.length > 0 && (
            <div>
              <div className="text-xs text-slate-400 mb-1">Return Stack</div>
              <div className="flex gap-2 flex-wrap">
                {execResult.return_stack.map((val, i) => (
                  <span
                    key={i}
                    className="text-xs font-mono bg-slate-900 text-blue-400 px-2 py-1 rounded"
                  >
                    {val}
                  </span>
                ))}
              </div>
            </div>
          )}

          {/* Storage updates */}
          {Object.keys(execResult.storage_updates).length > 0 && (
            <div>
              <div className="text-xs text-slate-400 mb-1">Storage After</div>
              <div className="bg-slate-900 rounded p-2 space-y-1">
                {Object.entries(execResult.storage_updates).map(([key, value]) => (
                  <div key={key} className="flex justify-between text-xs font-mono">
                    <span className="text-slate-400">{key}</span>
                    <span className="text-blue-400">{value}</span>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Trace log */}
          {execResult.trace.length > 0 && (
            <div>
              <div className="text-xs text-slate-400 mb-1">
                Trace ({execResult.trace.length} steps)
              </div>
              <pre className="text-xs font-mono text-slate-400 bg-slate-900 p-2 rounded max-h-40 overflow-y-auto">
                {execResult.trace.join('\n')}
              </pre>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
