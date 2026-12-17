// Original per-asset historical charts, with their simulation assumptions retained.
import { Disclosure, Page, PageHeader } from '../redesign/ui';
import { EquityCurves } from './EquityCurves';

/** The full methodology, kept word for word in meaning; one titled point each. */
const METHOD: Array<{ title: string; body: string }> = [
  {
    title: 'Model and execution matter',
    body: 'Astronomical positions are deterministic, but changing interpretations or calibration changes historical signals. Older archived curves use a daily exposure model that differs from the live bot’s fixed-unit holding behavior.',
  },
  {
    title: 'Validation is not an untouched test',
    body: 'The last 30% of the legacy data helped select rules and must be treated as reused validation. Revised calibration selects on training data only; a prospective record is still needed to establish predictive performance.',
  },
  {
    title: 'Simulation costs',
    body: 'The historical assumption is 3.5 basis points per side. Actual fees, funding and slippage vary. The strategy rebalances exposure daily; buy and hold keeps a fixed quantity over the same historical window.',
  },
  {
    title: 'Position sizes are model-specific',
    body: 'Legacy curves can include leveraged overlays that are disabled in the revised experimental model. Their results must not be presented as expected bot returns.',
  },
  {
    title: 'Execution omissions',
    body: 'These archived daily curves omit funding, slippage and intraday stop-losses.',
  },
];

export function BacktestPerformance() {
  return (
    <Page>
      <PageHeader
        title="Backtest"
        lead="What $10,000 became with the original model’s daily decisions, next to simply holding. Saved simulations, not the live bot."
      />

      <div className="flex flex-col gap-6">
        <EquityCurves />

        <div className="flex flex-col gap-3 px-1">
          <Disclosure title="How these were simulated">
            <dl className="grid gap-x-10 gap-y-6 pb-2 pt-3 md:grid-cols-2">
              {METHOD.map((point) => (
                <div key={point.title} className="flex flex-col gap-1.5">
                  <dt className="text-[16px] font-semibold text-ink">{point.title}</dt>
                  <dd className="text-[16px] leading-relaxed text-ink-2">{point.body}</dd>
                </div>
              ))}
            </dl>
          </Disclosure>
          <p className="text-[14px] leading-relaxed text-ink-muted">Historical simulations. Past performance does not guarantee future results.</p>
        </div>
      </div>
    </Page>
  );
}
