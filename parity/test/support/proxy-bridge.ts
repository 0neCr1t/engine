#!/usr/bin/env node
import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

interface Answer {
  options: [string[], string[]];
  branches: [number, string][];
}

const { PARITY_REAL_BRIDGE, PARITY_PROXY_FAULT = '', PARITY_PROXY_ONLY = '' } = process.env;

const alterations: Record<string, (answer: Answer) => void> = {
  'remove-option': ({ options }) => {
    options[0].pop();
  },
  'change-outcome': ({ branches }) => {
    for (const branch of branches) {
      const fields = branch[1].split('/');
      fields[2] = fields[2] === 'NONE;-1' ? 'SAND;5' : 'NONE;-1';
      branch[1] = fields.join('/');
    }
  },
  'move-probability': ({ branches }) => {
    if (branches.length < 2) return;
    const moved = branches[0][0] / 2;
    branches[0][0] -= moved;
    branches[1][0] += moved;
  },
};

const failures: Record<string, (id: string) => void> = {
  panic: (id) => send(JSON.stringify({ id, panic: 'proxy panic @ src/proxy.rs:1' })),
  crash: () => process.exit(70),
  hang: () => {
    hung = true;
  },
  garbage: () => send('{"id":'),
};

let hung = false;

function send(line: string): void {
  writeFileSync(1, `${line}\n`);
}

function answer(line: string, faulty: boolean): void {
  if (hung) return;
  if (!faulty) {
    send(line);
    return;
  }
  const parsed = JSON.parse(line);
  if (failures[PARITY_PROXY_FAULT]) {
    failures[PARITY_PROXY_FAULT](parsed.id);
    return;
  }
  if (parsed.branches) alterations[PARITY_PROXY_FAULT](parsed);
  send(JSON.stringify(parsed));
}

if (!PARITY_REAL_BRIDGE) throw new Error('PARITY_REAL_BRIDGE is not set');
if (PARITY_PROXY_FAULT && !alterations[PARITY_PROXY_FAULT] && !failures[PARITY_PROXY_FAULT]) {
  throw new Error(`unknown PARITY_PROXY_FAULT: ${PARITY_PROXY_FAULT}`);
}

const faults = [false];
const real = spawn(PARITY_REAL_BRIDGE, { stdio: ['pipe', 'pipe', 'inherit'] });
createInterface({ input: process.stdin })
  .on('line', (line) => {
    faults.push(PARITY_PROXY_FAULT !== '' && line.includes(PARITY_PROXY_ONLY));
    real.stdin.write(`${line}\n`);
  })
  .on('close', () => real.stdin.end());
createInterface({ input: real.stdout }).on('line', (line) => answer(line, faults.shift() ?? false));
