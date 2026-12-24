"use client";

import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { actionText } from "../lib/actions";
import { getJson, type Explanation, type GuardianAction } from "../lib/api";
import type { Incident } from "../lib/incidents";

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
    <li id={`incident-${i.key}`} className={`card ${i.severity}`}>
      <b>{i.severity.toUpperCase()}</b>: {i.rules.join(", ")}
      <div className="muted">
        Block {i.block} at {new Date(i.time * 1000).toLocaleTimeString()}
      </div>
      <div>Contract <code>{i.target}</code></div>
      <div>Transaction <code>{i.txHash}</code></div>
      {action && (
        <div className="guardian" role={action.outcome === "failed" ? "alert" : undefined}>
          {actionText(action)}
          {action.pause_tx && (
            <>
              {" "}
              <code>{action.pause_tx}</code>
            </>
          )}
        </div>
      )}

      {!asked && <button onClick={() => setAsked(true)}>Explain</button>}
      {explain.isLoading && <p className="muted">Explaining...</p>}
      {explain.isError && <p role="alert">Could not load an explanation.</p>}
      {explain.data && (
        <div className="explain">
          <span className="badge">
            {explain.data.source === "llm" ? "AI-generated, may be wrong" : "Automatic summary"}
          </span>
          <p>{explain.data.text}</p>
        </div>
      )}
    </li>
  );
}