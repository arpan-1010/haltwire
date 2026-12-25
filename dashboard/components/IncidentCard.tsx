"use client";

import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { actionText } from "../lib/actions";
import { getJson, type Explanation, type GuardianAction } from "../lib/api";
import type { Incident } from "../lib/incidents";
import CopyButton from "./CopyButton";

const short = (s: string) => (s.length > 22 ? `${s.slice(0, 10)}…${s.slice(-8)}` : s);

export default function IncidentCard({ incident: i, action }: { incident: Incident; action?: GuardianAction }) {
  const [asked, setAsked] = useState(false);
  const explain = useQuery({
    queryKey: ["explain", i.txHash, i.target],
    queryFn: () =>
      getJson<Explanation>(
        `/api/explain?tx=${encodeURIComponent(i.txHash)}&target=${encodeURIComponent(i.target)}`,
      ),
    enabled: asked,
    staleTime: Infinity,
    retry: false,
  });

  return (
    <li id={`incident-${i.key}`} className={`incident sev-${i.severity}`}>
      <div className="incident-head">
        <span className={`sev-badge ${i.severity}`}>{i.severity}</span>
        <div className="rules">
          {i.rules.map((r) => (
            <span className="chip" key={r}>{r}</span>
          ))}
        </div>
        <span className="time">
          Block {i.block} · {new Date(i.time * 1000).toLocaleTimeString()}
        </span>
      </div>

      <dl className="meta">
        <div>
          <dt>Contract</dt>
          <dd>
            <code title={i.target}>{short(i.target)}</code>
            <CopyButton value={i.target} label="contract address" />
          </dd>
        </div>
        <div>
          <dt>Transaction</dt>
          <dd>
            <code title={i.txHash}>{short(i.txHash)}</code>
            <CopyButton value={i.txHash} label="transaction hash" />
          </dd>
        </div>
      </dl>

      {action && (
        <div
          className={`guardian-chip ${action.outcome}`}
          role={action.outcome === "failed" ? "alert" : undefined}
        >
          <span>{actionText(action)}</span>
          {action.pause_tx && <code title={action.pause_tx}>{short(action.pause_tx)}</code>}
        </div>
      )}

      <div>
        {!asked && (
          <button className="btn" onClick={() => setAsked(true)}>
            Explain this incident
          </button>
        )}
        {explain.isLoading && <p className="muted">Explaining...</p>}
        {explain.isError && <p className="error-text" role="alert">Could not load an explanation.</p>}
        {explain.data && (
          <div className="explain">
            <span className="badge">
              {explain.data.source === "llm" ? "AI-generated, may be wrong" : "Automatic summary"}
            </span>
            <p>{explain.data.text}</p>
          </div>
        )}
      </div>
    </li>
  );
}