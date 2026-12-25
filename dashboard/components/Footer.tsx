import Image from "next/image";

const REPO = "https://github.com/arpan-1010/haltwire";

const LINKS = [
  ["Overview", "#overview"],
  ["Timeline", "#timeline"],
  ["Incidents", "#incidents"],
] as const;

const PROJECT = [
  ["GitHub", REPO],
  ["Evaluation", `${REPO}/blob/main/docs/evaluation.md`],
] as const;

export default function Footer() {
  return (
    <footer className="footer">
      <div className="footer-inner">
        <div className="footer-brand">
          <a className="brand-lockup" href="#overview" aria-label="Back to top">
            <Image src="/haltwire-mark.png" alt="" width={36} height={36} className="brand-logo" />
            <span className="brand-word">
              Halt<b>wire</b>
            </span>
          </a>
          <p>
            Watches protected contracts for exploit-like transactions and pauses them automatically when a critical
            attack is detected.
          </p>
        </div>

        <nav className="footer-col" aria-label="Footer">
          <h3>Dashboard</h3>
          <ul>
            {LINKS.map(([label, href]) => (
              <li key={href}>
                <a href={href}>{label}</a>
              </li>
            ))}
          </ul>
        </nav>

        <nav className="footer-col" aria-label="Project">
          <h3>Project</h3>
          <ul>
            {PROJECT.map(([label, href]) => (
              <li key={href}>
                <a href={href} target="_blank" rel="noopener noreferrer">
                  {label}
                </a>
              </li>
            ))}
          </ul>
        </nav>

        <div className="footer-col">
          <h3>Notice</h3>
          <p>
            Research prototype running on a local test chain. The demo contracts are deliberately vulnerable and have
            not been audited. Do not use them with real funds.
          </p>
        </div>
      </div>
      <div className="footer-bottom">
        <span>© {new Date().getFullYear()} Haltwire</span>
        <span>Detection results come from lab traffic, see the evaluation notes.</span>
      </div>
    </footer>
  );
}