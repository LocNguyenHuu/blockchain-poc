// App.tsx — Root layout for the blockchain dashboard.
//
// Three-panel layout:
//   Left   (40%) — Chain Explorer: browsable list of all blocks
//   Center (30%) — Transaction Panel: wallet + mempool
//   Right  (30%) — Network Monitor: peers, stats, mining button

import { ChainExplorer } from './components/ChainExplorer';
import { TransactionPanel } from './components/TransactionPanel';
import { NetworkMonitor } from './components/NetworkMonitor';

function App() {
  return (
    <div className="min-h-screen bg-slate-900 text-slate-100 flex flex-col">
      {/* Header */}
      <header className="border-b border-slate-700 px-6 py-4">
        <div className="flex items-center gap-3">
          <span className="text-xl">⛓</span>
          <h1 className="text-lg font-bold text-slate-100">Blockchain POC</h1>
          <span className="text-slate-500 text-sm">Rust + Go + TypeScript</span>
        </div>
      </header>

      {/* Three-panel body */}
      <main className="flex-1 flex overflow-hidden p-4 gap-4">
        {/* Left: Chain Explorer */}
        <div className="w-2/5 overflow-hidden">
          <ChainExplorer />
        </div>

        {/* Center: Transaction Panel */}
        <div className="w-[30%] overflow-hidden">
          <TransactionPanel />
        </div>

        {/* Right: Network Monitor */}
        <div className="w-[30%] overflow-hidden">
          <NetworkMonitor />
        </div>
      </main>
    </div>
  );
}

export default App;
