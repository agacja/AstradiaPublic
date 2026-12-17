export const fmtGenesisDate = (d: Date) => d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric', timeZone: 'UTC' });
export const fmtGenesisTime = (d: Date) =>
  `${d.toLocaleTimeString('en-US', { hourCycle: 'h23', hour: '2-digit', minute: '2-digit', second: '2-digit', timeZone: 'UTC' })} UTC`;
export const fmtCoord = (n: number) => `${n.toFixed(4)}°`.replace('-', '−');
