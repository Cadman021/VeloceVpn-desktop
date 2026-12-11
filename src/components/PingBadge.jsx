function pingClass(ms) {
  if (ms < 1100) return "ping-good";
  if (ms < 2500) return "ping-medium";
  return "ping-bad";
}

function signalLevel(ms) {
  if (ms < 1100) return 4;
  if (ms < 2500) return 3;
  if (ms < 3500) return 2;
  return 1;
}

export default function PingBadge({ ms, unreachable = false }) {
  if (unreachable || ms == null) {
    return <div className="ping-badge ping-bad">Timeout</div>;
  }
  return (
    <div className={`ping-badge ${pingClass(ms)}`}>
      <span className={`signal-bars bars-${signalLevel(ms)}`}>
        <span /><span /><span /><span />
      </span>
      {ms} ms
    </div>
  );
}
