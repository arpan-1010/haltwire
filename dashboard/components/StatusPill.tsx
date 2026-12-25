export type Level = "ok" | "down" | "unknown";

export default function StatusPill({ name, level, detail }: { name: string; level: Level; detail: string }) {
  return (
    <span className={`pill ${level}`} role="status" aria-label={`${name}: ${detail}`}>
      <span className="dot-status" aria-hidden="true" />
      <b>{name}</b>
      <small>{detail}</small>
    </span>
  );
}